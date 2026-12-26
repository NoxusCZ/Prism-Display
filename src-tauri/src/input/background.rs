use super::{point, Bounds, HidEvent};
use windows::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT, WPARAM},
    Graphics::Gdi::ScreenToClient,
    System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    },
    UI::{Input::KeyboardAndMouse::IsWindowEnabled, WindowsAndMessaging::*},
};

pub struct Pointer {
    bounds: Bounds,
    pressed: Option<(HWND, i32, i32)>,
    wheel: [f64; 2],
    last: Option<HWND>,
    typing: Option<(Browser, i32, i32)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Browser {
    root: HWND,
    pid: u32,
    hit: HWND,
}

// Chromium may expose a child HWND under the pointer. Key messages go to
// the owning widget, only while the same child remains under the click.
fn browser(hit: HWND) -> Option<Browser> {
    unsafe {
        let root = GetAncestor(hit, GA_ROOT);
        let mut class = [0u16; 64];
        let n = GetClassNameW(root, &mut class) as usize;
        if !class[..n]
            .iter()
            .copied()
            .eq("Chrome_WidgetWin_1".encode_utf16())
        {
            return None;
        }
        let pid = process(root);
        if pid == 0
            || pid != process(hit)
            || pid == std::process::id()
            || pid == process(GetForegroundWindow())
            || !IsWindowEnabled(root).as_bool()
        {
            return None;
        }
        // Other Chromium-based apps also use this window class.
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut path = [0u16; 1024];
        let mut len = path.len() as u32;
        let result = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(path.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(process);
        result.ok()?;
        let exe = String::from_utf16(&path[..len as usize]).ok()?;
        if !exe.rsplit('\\').next()?.eq_ignore_ascii_case("chrome.exe") {
            return None;
        }
        Some(Browser { root, pid, hit })
    }
}

fn packed(x: i32, y: i32) -> LPARAM {
    LPARAM(((x as u16 as u32) | ((y as u32) << 16)) as isize)
}

fn post(window: HWND, message: u32, flags: usize, pos: LPARAM) -> bool {
    unsafe { PostMessageW(Some(window), message, WPARAM(flags), pos).is_ok() }
}

fn process(window: HWND) -> u32 {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut pid));
    }
    pid
}

// Resolve only client content under a point on the extension. Never
// activate a window, move the system cursor or fall back to SendInput.
fn target(x: i32, y: i32) -> Option<(HWND, LPARAM)> {
    unsafe {
        let window = WindowFromPoint(POINT { x, y });
        if window.is_invalid() || !IsWindowEnabled(window).as_bool() {
            return None;
        }
        let pid = process(window);
        if pid == 0 || pid == std::process::id() || pid == process(GetForegroundWindow()) {
            return None;
        }
        let mut pt = POINT { x, y };
        let mut r = RECT::default();
        GetClientRect(window, &mut r).ok()?;
        if !ScreenToClient(window, &mut pt).as_bool()
            || pt.x < 0
            || pt.y < 0
            || pt.x >= r.right
            || pt.y >= r.bottom
        {
            return None;
        }
        Some((window, packed(pt.x, pt.y)))
    }
}

impl Pointer {
    pub fn new(bounds: Bounds) -> Self {
        Self {
            bounds,
            pressed: None,
            wheel: [0.; 2],
            last: None,
            typing: None,
        }
    }

    pub fn handle(&mut self, event: HidEvent) {
        self.route(event, target, browser, post)
    }

    fn route(
        &mut self,
        event: HidEvent,
        target: impl Fn(i32, i32) -> Option<(HWND, LPARAM)>,
        resolve: impl Fn(HWND) -> Option<Browser>,
        mut post: impl FnMut(HWND, u32, usize, LPARAM) -> bool,
    ) {
        match event {
            HidEvent::Text { .. } | HidEvent::KeyEvent { down: true, .. } => {
                let Some((dest, x, y)) = self.typing else {
                    return;
                };
                if target(x, y).and_then(|(hit, _)| resolve(hit)) != Some(dest) {
                    self.typing = None;
                    return;
                }
                match event {
                    HidEvent::Text { value } if !value.is_control() => {
                        for &unit in value.encode_utf16(&mut [0; 2]).iter() {
                            if !post(dest.root, WM_CHAR, unit as usize, LPARAM(1)) {
                                self.typing = None;
                                break;
                            }
                        }
                    }
                    HidEvent::KeyEvent { code, .. } => {
                        let vk = match code.as_str() {
                            "Backspace" => 8,
                            "Enter" => 13,
                            "ArrowLeft" => 37,
                            "ArrowRight" => 39,
                            "Delete" => 46,
                            _ => return,
                        };
                        if !post(dest.root, WM_KEYDOWN, vk, LPARAM(1))
                            || !post(dest.root, WM_KEYUP, vk, LPARAM(0xc0000001u32 as isize))
                        {
                            self.typing = None;
                        }
                    }
                    _ => {}
                }
            }
            HidEvent::MouseButton {
                x,
                y,
                button: 0,
                down,
            } => {
                let (x, y) = point(self.bounds, x, y);
                self.typing = None;
                let start = self.pressed.take();
                let Some((window, pos)) = target(x, y) else {
                    return;
                };
                if down {
                    self.pressed = Some((window, x, y));
                } else if start.is_some_and(|(w, a, b)| {
                    w == window && a.abs_diff(x) <= 8 && b.abs_diff(y) <= 8
                }) && post(window, WM_LBUTTONDOWN, 1, pos)
                    && post(window, WM_LBUTTONUP, 0, pos)
                {
                    self.typing = resolve(window).map(|dest| (dest, x, y));
                }
            }
            HidEvent::Scroll {
                dx,
                dy,
                at: Some([x, y]),
            } => {
                let (x, y) = point(self.bounds, x, y);
                let Some((window, _)) = target(x, y) else {
                    return;
                };
                if self.last != Some(window) {
                    self.wheel = [0.; 2];
                    self.last = Some(window);
                }
                for (i, (message, delta)) in [(WM_MOUSEHWHEEL, dx), (WM_MOUSEWHEEL, -dy)]
                    .into_iter()
                    .enumerate()
                {
                    self.wheel[i] += delta.clamp(-1200., 1200.);
                    let ticks = self.wheel[i] as i16;
                    self.wheel[i] -= ticks as f64;
                    if ticks != 0 {
                        post(window, message, (ticks as u16 as usize) << 16, packed(x, y));
                    }
                }
            }
            // Never route modifiers, gestures or global input to the game.
            _ => {}
        }
    }
}

#[test]
fn signed_monitor_coordinates() {
    assert_eq!(packed(-1920, -1).0 as u32, 0xffff_f880);
}

#[test]
fn game_mode_routes_only_clicks_and_scrolling() {
    let mut pointer = Pointer::new(Bounds {
        x: -101,
        y: 0,
        w: 101,
        h: 101,
    });
    let mut messages = vec![];
    let button = |down, x| HidEvent::MouseButton {
        down,
        x,
        y: 0.5,
        button: 0,
    };
    let scroll = HidEvent::Scroll {
        dx: 0.,
        dy: 0.6,
        at: Some([0., 0.5]),
    };
    for event in [
        HidEvent::KeyEvent {
            code: "KeyA".into(),
            down: true,
        },
        HidEvent::GestureZoom { scale: 2. },
        HidEvent::MouseMove { x: 0., y: 0.5 },
        button(false, 0.),
        button(true, 0.),
        button(false, 1.),
        button(true, 0.),
        button(false, 0.),
        scroll.clone(),
        scroll,
    ] {
        pointer.route(
            event,
            |x, y| Some((HWND::default(), packed(x + 101, y))),
            |_| None,
            |_, msg, flags, pt| {
                messages.push((msg, flags, pt.0));
                true
            },
        );
    }
    assert_eq!(
        messages,
        vec![
            (WM_LBUTTONDOWN, 1, packed(0, 50).0),
            (WM_LBUTTONUP, 0, packed(0, 50).0),
            (WM_MOUSEWHEEL, 0xffff0000, packed(-101, 50).0)
        ]
    );
}

#[test]
fn typing_requires_a_completed_background_browser_click_and_expires_on_change() {
    let mut pointer = Pointer::new(Bounds {
        x: 10,
        y: 30,
        w: 80,
        h: 80,
    });
    let hit = HWND(1usize as _);
    let root = HWND(2usize as _);
    let mut keys = vec![];
    let button = |down| HidEvent::MouseButton {
        down,
        x: 0.5,
        y: 0.5,
        button: 0,
    };
    let text = HidEvent::Text { value: 'ž' };
    let key = |code: &str| HidEvent::KeyEvent {
        code: code.into(),
        down: true,
    };
    for (event, pid) in [
        (text.clone(), 3),
        (button(true), 3),
        (text.clone(), 3),
        (button(false), 3),
        (text.clone(), 3),
        (key("CommandLeft"), 3),
        (key("Backspace"), 3),
        (text.clone(), 4),
        (text.clone(), 3),
        (button(true), 0),
        (button(false), 0),
        (text, 0),
    ] {
        pointer.route(
            event,
            |_, _| Some((hit, LPARAM(0))),
            |hit| (pid != 0).then_some(Browser { root, pid, hit }),
            |window, msg, value, _| {
                if window == root {
                    keys.push((msg, value))
                } else {
                    assert!(matches!(msg, WM_LBUTTONDOWN | WM_LBUTTONUP));
                }
                true
            },
        );
    }
    assert_eq!(
        keys,
        vec![(WM_CHAR, 'ž' as usize), (WM_KEYDOWN, 8), (WM_KEYUP, 8)]
    );
}
