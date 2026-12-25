use std::ffi::c_void;
#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}
type Event = *mut c_void;
extern "C" {
    fn CGEventCreateKeyboardEvent(src: Event, k: u16, down: bool) -> Event;
    fn CGEventCreateMouseEvent(src: Event, kind: u32, p: Point, b: u32) -> Event;
    fn CGEventCreateScrollWheelEvent(src: Event, unit: u32, count: u32, dy: i32, ...) -> Event;
    fn CGEventPost(tap: u32, event: Event);
    fn CGWarpMouseCursorPosition(p: Point) -> i32;
    fn CFRelease(obj: *const c_void);
}
const NULL: Event = std::ptr::null_mut();
unsafe fn post(e: Event) {
    if !e.is_null() {
        CGEventPost(0, e);
        CFRelease(e);
    }
}
fn mouse((x, y): (i32, i32), kind: u32, b: u32) {
    let p = Point {
        x: x as f64,
        y: y as f64,
    };
    unsafe {
        CGWarpMouseCursorPosition(p);
        post(CGEventCreateMouseEvent(NULL, kind, p, b))
    }
}
pub fn motion(p: (i32, i32), b: Option<u8>) {
    let (k, n) = match b {
        Some(0) => (6, 0),
        Some(2) => (7, 1),
        Some(_) => (27, 2),
        None => (5, 0),
    };
    mouse(p, k, n)
}
pub fn click(p: (i32, i32), button: u8, down: bool) {
    let (k, n) = match button {
        0 => (1, 0),
        2 => (3, 1),
        _ => (25, 2),
    };
    mouse(p, k + u32::from(!down), n)
}
pub fn scroll(dx: i32, dy: i32) {
    unsafe { post(CGEventCreateScrollWheelEvent(NULL, 0, 2, -dy, -dx)) }
}
pub fn key(code: &str, down: bool) {
    let keys = [
        "KeyA",
        "KeyS",
        "KeyD",
        "KeyF",
        "KeyH",
        "KeyG",
        "KeyZ",
        "KeyX",
        "KeyC",
        "KeyV",
        "",
        "KeyB",
        "KeyQ",
        "KeyW",
        "KeyE",
        "KeyR",
        "KeyY",
        "KeyT",
        "Digit1",
        "Digit2",
        "Digit3",
        "Digit4",
        "Digit6",
        "Digit5",
        "Equal",
        "Digit9",
        "Digit7",
        "Minus",
        "Digit8",
        "Digit0",
        "BracketRight",
        "KeyO",
        "KeyU",
        "BracketLeft",
        "KeyI",
        "KeyP",
        "Enter",
        "KeyL",
        "KeyJ",
        "Quote",
        "KeyK",
        "Semicolon",
        "Backslash",
        "Comma",
        "Slash",
        "KeyN",
        "KeyM",
        "Period",
        "Tab",
        "Space",
        "Backquote",
        "Backspace",
        "",
        "Escape",
        "MetaRight",
        "MetaLeft",
        "ShiftLeft",
        "CapsLock",
        "AltLeft",
        "ControlLeft",
        "ShiftRight",
        "AltRight",
        "ControlRight",
    ];
    let k = match code {
        "CommandLeft" => 55,
        "CommandRight" => 54,
        "ArrowUp" => 126,
        "ArrowDown" => 125,
        "ArrowRight" => 124,
        "ArrowLeft" => 123,
        "Delete" => 117,
        "Home" => 115,
        "End" => 119,
        "PageUp" => 116,
        "PageDown" => 121,
        _ => {
            if let Some(n) = keys.iter().position(|k| *k == code && !k.is_empty()) {
                n as u16
            } else {
                return;
            }
        }
    };
    unsafe { post(CGEventCreateKeyboardEvent(NULL, k, down)) }
}
