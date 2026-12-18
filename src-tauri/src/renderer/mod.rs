use crate::{display::failure, error::ResultOf};
use std::ffi::c_void;
#[cfg(target_os = "macos")]
mod macos_metal;
#[cfg(windows)]
mod windows_d3d11;
pub struct Surface(*mut c_void);

#[cfg(all(test, windows))]
pub(crate) struct TestWindow(windows::Win32::Foundation::HWND);

#[cfg(all(test, windows))]
impl TestWindow {
    pub fn hidden(w: u32, h: u32) -> (Self, Surface) {
        use windows::{core::w, Win32::UI::WindowsAndMessaging::*};
        let window = Self(
            unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("STATIC"),
                    w!(""),
                    WS_POPUP,
                    0,
                    0,
                    640,
                    360,
                    None,
                    None,
                    None,
                    None,
                )
            }
            .unwrap(),
        );
        let ptr = unsafe { pd_surface(window.0 .0, w, h) };
        assert!(!ptr.is_null(), "{:?}", failure());
        (window, Surface(ptr))
    }
}
#[cfg(all(test, windows))]
impl Drop for TestWindow {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(self.0);
        }
    }
}
pub trait GpuSurface: Sized {
    fn attach(window: &tauri::WebviewWindow, w: u32, h: u32) -> ResultOf<Self>;
    fn device(&self) -> *mut c_void;
    /// # Safety
    /// Only accepts a live texture from the matching decoder.
    /// Returns false if the surface was busy and skipped this frame.
    unsafe fn present(&mut self, frame: *mut c_void) -> ResultOf<bool>;
}
extern "C" {
    fn pd_surface(view: *mut c_void, w: u32, h: u32) -> *mut c_void;
    fn pd_device(surface: *mut c_void) -> *mut c_void;
    fn pd_present(surface: *mut c_void, t: *mut c_void) -> i32;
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
    unsafe fn present(&mut self, t: *mut c_void) -> ResultOf<bool> {
        match pd_present(self.0, t) {
            1 => Ok(true),
            0 => Ok(false),
            _ => Err(failure()),
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe { pd_surface_free(self.0) }
    }
}
