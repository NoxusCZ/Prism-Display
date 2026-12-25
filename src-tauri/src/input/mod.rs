use crate::{display::Bounds, protocol::HidEvent};
use std::collections::HashSet;
#[cfg(windows)]
pub mod background;
#[cfg(windows)]
mod windows_hid;
#[cfg(windows)]
use windows_hid as os;
#[cfg(target_os = "macos")]
mod macos_hid;
#[cfg(target_os = "macos")]
use macos_hid as os;
pub fn point(b: Bounds, x: f64, y: f64) -> (i32, i32) {
    let axis = |v: f64, origin: i32, size: i32| {
        origin + (v.clamp(0., 1.) * (size - 1).max(0) as f64).round() as i32
    };
    (axis(x, b.x, b.w), axis(y, b.y, b.h))
}
pub struct Input {
    bounds: Bounds,
    keys: HashSet<String>,
    buttons: HashSet<u8>,
    pos: (i32, i32),
}
impl Input {
    pub fn new(bounds: Bounds) -> Self {
        Self {
            bounds,
            keys: HashSet::new(),
            buttons: HashSet::new(),
            pos: (bounds.x, bounds.y),
        }
    }
    pub fn handle(&mut self, e: HidEvent) {
        match e {
            #[cfg(windows)]
            HidEvent::Text { value } if !value.is_control() => os::text(value),
            HidEvent::MouseMove { x, y } => {
                self.pos = point(self.bounds, x, y);
                os::motion(self.pos, self.buttons.iter().next().copied())
            }
            HidEvent::MouseButton { x, y, button, down } if button <= 2 => {
                self.pos = point(self.bounds, x, y);
                if down {
                    self.buttons.insert(button);
                } else {
                    self.buttons.remove(&button);
                }
                os::click(self.pos, button, down)
            }
            HidEvent::Scroll { dx, dy, at } => {
                if let Some([x, y]) = at {
                    self.pos = point(self.bounds, x, y);
                }
                os::motion(self.pos, None);
                os::scroll(
                    dx.clamp(-1200., 1200.) as i32,
                    dy.clamp(-1200., 1200.) as i32,
                )
            }
            HidEvent::KeyEvent { code, down } if code.len() < 32 => {
                if down {
                    self.keys.insert(code.clone());
                } else {
                    self.keys.remove(&code);
                }
                os::key(&code, down)
            }
            HidEvent::GestureZoom { scale } => {
                os::key("ControlLeft", true);
                os::scroll(0, if scale > 1. { -120 } else { 120 });
                os::key("ControlLeft", false)
            }
            _ => {}
        }
    }
}
impl Drop for Input {
    fn drop(&mut self) {
        for key in &self.keys {
            os::key(key, false)
        }
        for &b in &self.buttons {
            os::click(self.pos, b, false)
        }
    }
}
#[test]
fn clamps_to_monitor() {
    let b = Bounds {
        x: -1920,
        y: 50,
        w: 1920,
        h: 1080,
    };
    assert_eq!(point(b, -1., 2.), (-1920, 1129));
    assert_eq!(point(b, 1., 0.), (-1, 50));
}
