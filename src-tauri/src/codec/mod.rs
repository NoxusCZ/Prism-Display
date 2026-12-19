use crate::{
    display::{failure, Native},
    error::ResultOf,
};
use std::ffi::c_void;
#[cfg(target_os = "macos")]
mod macos_vt;
#[cfg(windows)]
mod windows_mf;
pub trait HardwareEncoder: Sized {
    fn create(display: &Native) -> ResultOf<Self>;
    /// # Safety
    /// The texture must belong to the capture device and stay alive for this call.
    unsafe fn encode(&mut self, texture: *mut c_void, key: bool) -> ResultOf<Vec<u8>>;
}
pub trait HardwareDecoder: Sized {
    fn create(surface: &crate::renderer::Surface, hz: u32) -> ResultOf<Self>;
    fn decode(&mut self, data: &[u8]) -> ResultOf<Option<*mut c_void>>;
}
extern "C" {
    fn pd_encode(ctx: *mut c_void, texture: *mut c_void, key: bool, data: *mut *const u8) -> i32;
    fn pd_encoder_free(ctx: *mut c_void);
    fn pd_decoder_free(ctx: *mut c_void);
    fn pd_decode(ctx: *mut c_void, data: *const u8, len: i32, texture: *mut *mut c_void) -> i32;
}
pub struct Encoder(*mut c_void);
pub struct Decoder(*mut c_void);
impl Drop for Encoder {
    fn drop(&mut self) {
        unsafe { pd_encoder_free(self.0) }
    }
}
impl Drop for Decoder {
    fn drop(&mut self) {
        unsafe { pd_decoder_free(self.0) }
    }
}
impl Encoder {
    pub fn set_bitrate(&mut self, bits: u32) {
        extern "C" {
            fn pd_bitrate(ctx: *mut c_void, bits: u32);
        }
        unsafe { pd_bitrate(self.0, bits) }
    }

    unsafe fn submit(&mut self, texture: *mut c_void, key: bool) -> ResultOf<Vec<u8>> {
        let mut p = std::ptr::null();
        let len = pd_encode(self.0, texture, key, &mut p);
        if len < 0 {
            return Err(failure());
        }
        if len == 0 {
            return Ok(vec![]);
        }
        Ok(std::slice::from_raw_parts(p, len as usize).to_vec())
    }
}
impl Decoder {
    fn submit(&mut self, data: &[u8]) -> ResultOf<Option<*mut c_void>> {
        let mut p = std::ptr::null_mut();
        match unsafe { pd_decode(self.0, data.as_ptr(), data.len() as i32, &mut p) } {
            0 => Ok(None),
            1 => Ok(Some(p)),
            _ => Err(failure()),
        }
    }
}
