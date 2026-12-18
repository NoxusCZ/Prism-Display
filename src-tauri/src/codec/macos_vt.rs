use super::*;
extern "C" {
    fn pd_encoder(capture: *mut c_void) -> *mut c_void;
    fn pd_decoder(surface: *mut c_void, hz: u32) -> *mut c_void;
}
impl HardwareEncoder for Encoder {
    fn create(display: &Native) -> ResultOf<Self> {
        let ctx = unsafe { pd_encoder(display.ptr) };
        if ctx.is_null() {
            Err(failure())
        } else {
            Ok(Self(ctx))
        }
    }
    unsafe fn encode(&mut self, texture: *mut c_void, key: bool) -> ResultOf<Vec<u8>> {
        self.submit(texture, key)
    }
}
impl HardwareDecoder for Decoder {
    fn create(surface: &crate::renderer::Surface, hz: u32) -> ResultOf<Self> {
        let ctx = unsafe { pd_decoder(crate::renderer::GpuSurface::device(surface), hz) };
        if ctx.is_null() {
            Err(failure())
        } else {
            Ok(Self(ctx))
        }
    }
    fn decode(&mut self, data: &[u8]) -> ResultOf<Option<*mut c_void>> {
        self.submit(data)
    }
}
