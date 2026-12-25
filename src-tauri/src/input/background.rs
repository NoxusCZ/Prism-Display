use super::{point, Bounds, HidEvent};
use windows::Win32::{
    Foundation::{HWND, LPARAM, POINT, RECT, WPARAM},
    Graphics::Gdi::ScreenToClient,
    UI::{Input::KeyboardAndMouse::IsWindowEnabled, WindowsAndMessaging::*},
};

pub struct Pointer {
    bounds: Bounds,
    pressed: Option<(HWND, i32, i32)>,
    wheel: [f64; 2],
    last: Option<HWND>,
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
        }
    }

    pub fn handle(&mut self, event: HidEvent) {
        self.route(event, target, post)
    }

    fn route(
        &mut self,
        event: HidEvent,
        target: impl Fn(i32, i32) -> Option<(HWND, LPARAM)>,
        mut post: impl FnMut(HWND, u32, usize, LPARAM) -> bool,
    ) {
        match event {
            HidEvent::MouseButton {
                x,
                y,
                button: 0,
                down,
            } => {
                let (x, y) = point(self.bounds, x, y);
                let start = self.pressed.take();
                let Some((window, pos)) = target(x, y) else {
                    return;
                };
                if down {
                    self.pressed = Some((window, x, y));
                } else if start.is_some_and(|(w, a, b)| {
                    w == window && a.abs_diff(x) <= 8 && b.abs_diff(y) <= 8
                }) && post(window, WM_LBUTTONDOWN, 1, pos)
                {
                    post(window, WM_LBUTTONUP, 0, pos);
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
            // No keyboard, modified gestures, drags, or global input.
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
