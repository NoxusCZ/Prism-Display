use crate::{display::failure, error::ResultOf};
use std::ffi::c_void;
#[cfg(target_os = "macos")]
mod macos_metal;
#[cfg(windows)]
mod windows_d3d11;
pub struct Surface(*mut c_void);
pub trait GpuSurface: Sized {
    fn attach(window: &tauri::WebviewWindow, w: u32, h: u32) -> ResultOf<Self>;
    fn device(&self) -> *mut c_void;
    /// # Safety
    /// Only accepts a live texture from the matching decoder.
    unsafe fn present(&mut self, frame: *mut c_void) -> ResultOf<()>;
}
extern "C" {
    fn pd_surface(view: *mut c_void, w: u32, h: u32) -> *mut c_void;
    fn pd_device(surface: *mut c_void) -> *mut c_void;
    fn pd_present(surface: *mut c_void, t: *mut c_void) -> bool;
    fn pd_surface_free(surface: *mut c_void);
}
impl GpuSurface for Surface {
    fn attach(window: &tauri::WebviewWindow, w: u32, h: u32) -> ResultOf<Self> {
        #[cfg(windows)]
        let view = windows_d3d11::view(window)?;
        #[cfg(target_os = "macos")]
        let view = macos_metal::view(window)?;
        let p = unsafe { pd_surface(view, w, h) };
        if p.is_null() {
            Err(failure())
        } else {
            Ok(Self(p))
        }
    }
    fn device(&self) -> *mut c_void {
        unsafe { pd_device(self.0) }
    }
    unsafe fn present(&mut self, t: *mut c_void) -> ResultOf<()> {
        if pd_present(self.0, t) {
            Ok(())
        } else {
            Err(failure())
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe { pd_surface_free(self.0) }
    }
}
