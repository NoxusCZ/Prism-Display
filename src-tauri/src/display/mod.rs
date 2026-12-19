pub mod watchdog;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::Display;
#[cfg(windows)]
pub(crate) use windows::DisplayAwake;
#[cfg(target_os = "macos")]
mod macos;
use crate::{
    error::{Error, ResultOf},
    protocol::DisplayConfig,
};
#[cfg(target_os = "macos")]
pub use macos::Display;
#[cfg(target_os = "macos")]
pub(crate) use macos::DisplayAwake;
use std::ffi::{c_char, c_void, CStr};
#[repr(C)]
#[derive(Default, Debug, Clone, Copy)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
pub trait VirtualDisplayHost: Sized {
    fn mount(cfg: DisplayConfig) -> ResultOf<Self>;
    fn bounds(&self) -> Bounds;
}
pub trait FrameCapturer {
    // Borrowed native texture, valid until the next acquire.
    fn acquire(&mut self, timeout: u32) -> ResultOf<Option<*mut c_void>>;
}
extern "C" {
    fn pd_open(
        extend: bool,
        w: u32,
        h: u32,
        hz: u32,
        retina: bool,
        x: i32,
        y: i32,
        bounds: *mut Bounds,
    ) -> *mut c_void;
    fn pd_close(ctx: *mut c_void);
    fn pd_next(ctx: *mut c_void, ms: u32, texture: *mut *mut c_void) -> i32;
    fn pd_error() -> *const c_char;
}
pub(crate) fn failure() -> Error {
    Error::Message(
        unsafe { CStr::from_ptr(pd_error()) }
            .to_string_lossy()
            .into_owned(),
    )
}
pub struct Native {
    pub(crate) ptr: *mut c_void,
    bounds: Bounds,
    pub repeated: bool,
}
impl Native {
    fn new(c: DisplayConfig) -> ResultOf<Self> {
        if !c.valid() {
            return Err(Error::Message("Unsupported display configuration".into()));
        }
        let mut bounds = Bounds::default();
        let ptr = unsafe {
            pd_open(
                c.mode == crate::protocol::Mode::Extend,
                c.width,
                c.height,
                c.refresh_rate,
                c.hidpi,
                c.position.x,
                c.position.y,
                &mut bounds,
            )
        };
        if ptr.is_null() {
            return Err(failure());
        }
        Ok(Self {
            ptr,
            bounds,
            repeated: false,
        })
    }
}
impl Drop for Native {
    fn drop(&mut self) {
        unsafe { pd_close(self.ptr) }
    }
}
impl FrameCapturer for Native {
    fn acquire(&mut self, timeout: u32) -> ResultOf<Option<*mut c_void>> {
        let mut frame = std::ptr::null_mut();
        match unsafe { pd_next(self.ptr, timeout, &mut frame) } {
            0 => Ok(None),
            code @ (1 | 2) => {
                self.repeated = code == 2;
                Ok(Some(frame))
            }
            _ => Err(failure()),
        }
    }
}
