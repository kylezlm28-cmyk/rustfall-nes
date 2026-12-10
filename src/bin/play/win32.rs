//! Window, keyboard and clock using the Windows API, without external libraries.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use crate::app::{App, Keys};
use crate::assets::Assets;
use crate::audio::Output;
use crate::gamepad::Gamepads;
use crate::nes;
use crate::prefs::Preferences;
use crate::records::Records;
use crate::render::{draw, volume_bar, Canvas, SCREEN_H, SCREEN_W};
use crate::sound::{Driver, FPS};
use rustfall::Buttons;

const SCALE: i32 = 3;
/// Frames with the volume bar on screen.
const VOLUME_FRAMES: u32 = 90;

type Handle = *mut c_void;
type WndProc = unsafe extern "system" fn(Handle, u32, usize, isize) -> isize;

#[repr(C)]
struct WndClass {
    style: u32,
    wnd_proc: WndProc,
    cls_extra: i32,
    wnd_extra: i32,
    instance: Handle,
    icon: Handle,
    cursor: Handle,
    background: Handle,
    menu_name: *const u16,
    class_name: *const u16,
}

#[repr(C)]
struct Msg {
    hwnd: Handle,
    message: u32,
    w: usize,
    l: isize,
    time: u32,
    x: i32,
    y: i32,
}

#[repr(C)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct BitmapInfo {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_ppm: i32,
    y_ppm: i32,
    clr_used: u32,
    clr_important: u32,
    colors: [u32; 1],
}

/// `WINDOWPLACEMENT`: where the window was before fullscreen.
#[repr(C)]
#[derive(Default)]
struct Placement {
    length: u32,
    flags: u32,
    show: u32,
    points: [i32; 4],
    normal: [i32; 4],
}

/// `MONITORINFO`.
#[repr(C)]
#[derive(Default)]
struct MonitorInfo {
    size: u32,
    monitor: [i32; 4],
    work: [i32; 4],
    flags: u32,
}

#[link(name = "user32")]
extern "system" {
    fn GetWindowLongW(hwnd: Handle, index: i32) -> i32;
    fn SetWindowLongW(hwnd: Handle, index: i32, value: i32) -> i32;
    fn GetWindowPlacement(hwnd: Handle, placement: *mut Placement) -> i32;
    fn SetWindowPlacement(hwnd: Handle, placement: *const Placement) -> i32;
    fn MonitorFromWindow(hwnd: Handle, flags: u32) -> Handle;
    fn GetMonitorInfoW(monitor: Handle, info: *mut MonitorInfo) -> i32;
    fn SetWindowPos(hwnd: Handle, after: Handle, x: i32, y: i32, w: i32, h: i32, flags: u32)
        -> i32;
    fn SetCursor(cursor: Handle) -> Handle;
    fn GetForegroundWindow() -> Handle;
    fn RegisterClassW(class: *const WndClass) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Handle,
        menu: Handle,
        instance: Handle,
        param: Handle,
    ) -> Handle;
    fn DefWindowProcW(hwnd: Handle, msg: u32, w: usize, l: isize) -> isize;
    fn PeekMessageW(msg: *mut Msg, hwnd: Handle, min: u32, max: u32, remove: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
    fn PostQuitMessage(code: i32);
    fn GetDC(hwnd: Handle) -> Handle;
    fn ReleaseDC(hwnd: Handle, dc: Handle) -> i32;
    fn GetClientRect(hwnd: Handle, rect: *mut Rect) -> i32;
    fn AdjustWindowRect(rect: *mut Rect, style: u32, menu: i32) -> i32;
    fn LoadCursorW(instance: Handle, name: *const u16) -> Handle;
    fn SetProcessDPIAware() -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn StretchDIBits(
        dc: Handle,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        bits: *const c_void,
        info: *const BitmapInfo,
        usage: u32,
        rop: u32,
    ) -> i32;
    fn SetStretchBltMode(dc: Handle, mode: i32) -> i32;
    fn PatBlt(dc: Handle, x: i32, y: i32, w: i32, h: i32, rop: u32) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Handle;
}

#[link(name = "winmm")]
extern "system" {
    fn timeBeginPeriod(ms: u32) -> u32;
    fn timeEndPeriod(ms: u32) -> u32;
}

const WM_DESTROY: u32 = 0x0002;
const WM_KILLFOCUS: u32 = 0x0008;
const WM_QUIT: u32 = 0x0012;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_SETCURSOR: u32 = 0x0020;
const WM_KEYDOWN: u32 = 0x0100;
const WM_KEYUP: u32 = 0x0101;
const WS_OVERLAPPEDWINDOW_VISIBLE: u32 = 0x10cf_0000;

const START_BIT: u32 = 0x100;
const BACK_BIT: u32 = 0x200;
const MUTE_BIT: u32 = 0x400;
const SELECT_BIT: u32 = 0x800;
const FULLSCREEN_BIT: u32 = 0x1000;
const LOUDER_BIT: u32 = 0x2000;
const QUIETER_BIT: u32 = 0x4000;

/// The window is in fullscreen, without the mouse pointer.
static FULLSCREEN: AtomicBool = AtomicBool::new(false);
/// Keys pressed right now.
static DOWN: AtomicU32 = AtomicU32::new(0);
/// Keys tapped since the last frame, so that short presses are not lost.
static TAPPED: AtomicU32 = AtomicU32::new(0);

fn key_bit(virtual_key: usize) -> u32 {
    match virtual_key {
        0x25 => u32::from(Buttons::LEFT.0),
        0x26 => u32::from(Buttons::UP.0),
        0x27 => u32::from(Buttons::RIGHT.0),
        0x28 => u32::from(Buttons::DOWN.0),
        0x58 => u32::from(Buttons::A.0), // X
        0x5a => u32::from(Buttons::B.0), // Z
        0x0d => START_BIT,
        0x10 => SELECT_BIT, // Shift
        0x1b => BACK_BIT,
        0x4d => MUTE_BIT,           // M
        0x7a => FULLSCREEN_BIT,     // F11
        0xbb | 0x6b => LOUDER_BIT,  // + (main keyboard or numeric keypad)
        0xbd | 0x6d => QUIETER_BIT, // -
        _ => 0,
    }
}

unsafe extern "system" fn window_proc(hwnd: Handle, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        WM_KEYDOWN => {
            // Bit 30 indicates keyboard auto-repeat.
            if l & (1 << 30) == 0 {
                DOWN.fetch_or(key_bit(w), Ordering::Relaxed);
                TAPPED.fetch_or(key_bit(w), Ordering::Relaxed);
            }
            0
        }
        WM_KEYUP => {
            DOWN.fetch_and(!key_bit(w), Ordering::Relaxed);
            0
        }
        WM_KILLFOCUS => {
            DOWN.store(0, Ordering::Relaxed);
            0
        }
        WM_ERASEBKGND => 1,
        // Over the game area (`HTCLIENT`), fullscreen hides the pointer.
        WM_SETCURSOR if l & 0xffff == 1 && FULLSCREEN.load(Ordering::Relaxed) => {
            SetCursor(std::ptr::null_mut());
            1
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

/// Returns the game keys and the freshly tapped ones, for window commands.
fn read_keys() -> (Keys, u32) {
    let tapped = TAPPED.swap(0, Ordering::Relaxed);
    let bits = DOWN.load(Ordering::Relaxed) | tapped;
    let keys = Keys {
        pad: Buttons(bits as u8),
        start: bits & START_BIT != 0,
        select: bits & SELECT_BIT != 0,
        back: bits & BACK_BIT != 0,
        up_rotates: bits & u32::from(Buttons::UP.0) != 0,
    };
    (keys, tapped)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Where to draw the frame in an area of `cw` by `ch`: `(x, y, width, height)`.
/// The enlargement is a whole number, so every NES pixel has the same size;
/// with a fraction (4.5 on a 1080-line screen) the strokes of the letters come
/// out uneven. Only an area smaller than the frame shrinks it.
fn fit(cw: i32, ch: i32) -> (i32, i32, i32, i32) {
    let (sw, sh) = (SCREEN_W as i32, SCREEN_H as i32);
    let scale = (cw / sw).min(ch / sh);
    let (w, h) = if scale > 0 {
        (sw * scale, sh * scale)
    } else if cw * sh > ch * sw {
        (ch * sw / sh, ch)
    } else {
        (cw, cw * sh / sw)
    };
    ((cw - w) / 2, (ch - h) / 2, w, h)
}

/// Draws the buffer enlarged and centered, keeping the aspect ratio.
unsafe fn present(hwnd: Handle, canvas: &Canvas) {
    let mut area = Rect {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetClientRect(hwnd, &mut area);
    let (cw, ch) = (area.right, area.bottom);
    if cw <= 0 || ch <= 0 {
        return;
    }
    let (sw, sh) = (SCREEN_W as i32, SCREEN_H as i32);
    let (x, y, w, h) = fit(cw, ch);
    let info = BitmapInfo {
        size: 40,
        width: sw,
        height: -sh,
        planes: 1,
        bit_count: 32,
        compression: 0,
        size_image: 0,
        x_ppm: 0,
        y_ppm: 0,
        clr_used: 0,
        clr_important: 0,
        colors: [0],
    };
    const BLACKNESS: u32 = 0x42;
    const SRCCOPY: u32 = 0x00cc_0020;
    let dc = GetDC(hwnd);
    PatBlt(dc, 0, 0, x, ch, BLACKNESS);
    PatBlt(dc, x + w, 0, cw - x - w, ch, BLACKNESS);
    PatBlt(dc, 0, 0, cw, y, BLACKNESS);
    PatBlt(dc, 0, y + h, cw, ch - y - h, BLACKNESS);
    SetStretchBltMode(dc, 3);
    StretchDIBits(
        dc,
        x,
        y,
        w,
        h,
        0,
        0,
        sw,
        sh,
        canvas.pixels.as_ptr().cast(),
        &info,
        0,
        SRCCOPY,
    );
    ReleaseDC(hwnd, dc);
}

/// Switches between the normal window and a borderless one covering the
/// monitor. `saved` keeps where the window was while fullscreen lasts.
unsafe fn set_fullscreen(hwnd: Handle, on: bool, saved: &mut Option<Placement>) {
    const GWL_STYLE: i32 = -16;
    const NEAREST: u32 = 2;
    const NO_OWNER_Z_ORDER: u32 = 0x200;
    const FRAME_CHANGED: u32 = 0x20;
    const KEEP_PLACE: u32 = 0x1 | 0x2 | 0x4; // without changing size, position and order
    const BORDERS: i32 = 0x00cf_0000; // `WS_OVERLAPPEDWINDOW`
    let style = GetWindowLongW(hwnd, GWL_STYLE);
    if on && saved.is_none() {
        let mut placement = Placement {
            length: std::mem::size_of::<Placement>() as u32,
            ..Placement::default()
        };
        let mut info = MonitorInfo {
            size: std::mem::size_of::<MonitorInfo>() as u32,
            ..MonitorInfo::default()
        };
        if GetWindowPlacement(hwnd, &mut placement) == 0
            || GetMonitorInfoW(MonitorFromWindow(hwnd, NEAREST), &mut info) == 0
        {
            return;
        }
        *saved = Some(placement);
        FULLSCREEN.store(true, Ordering::Relaxed);
        SetWindowLongW(hwnd, GWL_STYLE, style & !BORDERS);
        let [left, top, right, bottom] = info.monitor;
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(), // `HWND_TOP`
            left,
            top,
            right - left,
            bottom - top,
            NO_OWNER_Z_ORDER | FRAME_CHANGED,
        );
    } else if !on {
        let Some(placement) = saved.take() else {
            return;
        };
        FULLSCREEN.store(false, Ordering::Relaxed);
        SetWindowLongW(hwnd, GWL_STYLE, style | BORDERS);
        SetWindowPlacement(hwnd, &placement);
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            KEEP_PLACE | NO_OWNER_Z_ORDER | FRAME_CHANGED,
        );
    }
}

pub fn run() {
    // SAFETY: direct calls to the Windows API with structures in C layout; the
    // strings and the buffer live through the whole call that uses them.
    unsafe {
        SetProcessDPIAware();
        let instance = GetModuleHandleW(std::ptr::null());
        let class_name = wide("RustTetrisWindow");
        let class = WndClass {
            style: 0,
            wnd_proc: window_proc,
            cls_extra: 0,
            wnd_extra: 0,
            instance,
            icon: std::ptr::null_mut(),
            cursor: LoadCursorW(std::ptr::null_mut(), 32512 as *const u16),
            background: std::ptr::null_mut(),
            menu_name: std::ptr::null(),
            class_name: class_name.as_ptr(),
        };
        assert!(
            RegisterClassW(&class) != 0,
            "could not register the window class"
        );

        let mut size = Rect {
            left: 0,
            top: 0,
            right: SCREEN_W as i32 * SCALE,
            bottom: SCREEN_H as i32 * SCALE,
        };
        AdjustWindowRect(&mut size, WS_OVERLAPPEDWINDOW_VISIBLE, 0);
        let title = wide("RustTetris");
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW_VISIBLE,
            i32::MIN, // CW_USEDEFAULT
            i32::MIN,
            size.right - size.left,
            size.bottom - size.top,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null_mut(),
        );
        assert!(!hwnd.is_null(), "could not create the window");

        timeBeginPeriod(1);
        let frame = Duration::from_secs_f64(1.0 / FPS);
        let mut next = Instant::now();
        // Without the ROM, uses its own graphics.
        let assets = Assets::find(std::env::args_os().nth(1).map(Into::into));
        let mut app = match &assets {
            Some(assets) => {
                let mut app = App::with_title();
                app.set_records([false, true].map(|b_type| {
                    Records::load(
                        Records::default_path(b_type),
                        assets.default_records(b_type),
                    )
                }));
                app.set_program(assets.prg());
                app
            }
            None => App::new(),
        };
        let path = Preferences::default_path();
        let mut prefs = Preferences::load(path.as_deref());
        let mut saved_prefs = prefs;
        app.restore(prefs.choices);
        let mut placement = None;
        set_fullscreen(hwnd, prefs.fullscreen, &mut placement);
        let mut volume_shown = 0u32;
        let mut canvas = Canvas::new();
        // The sound comes from the ROM's driver; without it or a device, it is silent.
        let mut driver = assets.as_ref().and_then(|a| Driver::new(a.prg()).ok());
        let mut output = Output::open();
        let mut samples = Vec::new();
        let mut gamepads = Gamepads::default();
        'main: loop {
            let mut msg: Msg = std::mem::zeroed();
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, 1) != 0 {
                if msg.message == WM_QUIT {
                    break 'main;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if Instant::now() < next {
                std::thread::sleep(Duration::from_millis(1));
                continue;
            }
            next += frame;
            // After a long stall (dragging the window), the game does not speed up.
            if Instant::now() > next + frame * 5 {
                next = Instant::now() + frame;
            }
            let (mut keys, tapped) = read_keys();
            // XInput answers even without focus; the gamepad is ignored then.
            let pads = gamepads.read();
            if GetForegroundWindow() == hwnd {
                keys = keys.merge(pads);
            }
            if tapped & FULLSCREEN_BIT != 0 {
                prefs.fullscreen = !prefs.fullscreen;
                set_fullscreen(hwnd, prefs.fullscreen, &mut placement);
            }
            if tapped & MUTE_BIT != 0 {
                prefs.muted = !prefs.muted;
                volume_shown = VOLUME_FRAMES;
            }
            for (bit, louder) in [(LOUDER_BIT, true), (QUIETER_BIT, false)] {
                if tapped & bit != 0 {
                    prefs.change_volume(louder);
                    volume_shown = VOLUME_FRAMES;
                }
            }
            if !app.step(keys) {
                break;
            }
            if let (Some(sound), Some(output)) = (driver.as_mut(), output.as_mut()) {
                samples.clear();
                if sound.frame(app.request, &mut samples).is_err() {
                    driver = None;
                } else {
                    samples.iter_mut().for_each(|s| *s = prefs.scale(*s));
                    output.push(&samples);
                }
            }
            match &assets {
                Some(assets) => nes::draw(&mut canvas, &app, assets),
                None => draw(&mut canvas, &app),
            }
            if volume_shown > 0 {
                volume_shown -= 1;
                volume_bar(&mut canvas, prefs.volume, prefs.muted);
            }
            present(hwnd, &canvas);
            prefs.choices = app.choices;
            if prefs != saved_prefs {
                saved_prefs = prefs;
                // Failing to save does not interrupt the game.
                if let Some(Err(e)) = path.as_deref().map(|p| prefs.save(p)) {
                    eprintln!("could not save the settings: {e}");
                }
            }
        }
        app.shutdown();
        timeEndPeriod(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_is_enlarged_by_whole_numbers() {
        assert_eq!(fit(768, 720), (0, 0, 768, 720));
        assert_eq!(fit(1920, 1080), (448, 60, 1024, 960));
        assert_eq!(fit(2560, 1440), (512, 0, 1536, 1440));
        assert_eq!(fit(1000, 500), (244, 10, 512, 480));
        // Smaller than the frame: shrinks keeping the aspect ratio.
        assert_eq!(fit(128, 240), (0, 60, 128, 120));
    }
}
