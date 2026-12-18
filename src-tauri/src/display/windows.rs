use super::*;
// The native DXGI context owns the Parsec VDD lease, including its keepalive.
pub type Display = Native;
impl Native {
    pub fn pointer(&self) -> [f32; 2] {
        extern "C" {
            fn pd_pointer(c: *mut c_void, xy: *mut f32);
        }
        let mut p = [-1.; 2];
        unsafe { pd_pointer(self.ptr, p.as_mut_ptr()) };
        p
    }
}
impl VirtualDisplayHost for Display {
    fn mount(config: DisplayConfig) -> ResultOf<Self> {
        Self::new(config)
    }
    fn bounds(&self) -> Bounds {
        self.bounds
    }
}
