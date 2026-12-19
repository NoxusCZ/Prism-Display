use super::*;

#[link(name = "kernel32")]
extern "system" {
    fn SetThreadExecutionState(flags: u32) -> u32;
}

// Windows associates power requests with the calling thread.
#[derive(Default)]
pub(crate) struct DisplayAwake {
    previous: Option<u32>,
    thread_bound: std::marker::PhantomData<*mut ()>,
}

impl DisplayAwake {
    pub(crate) fn refresh(&mut self) -> bool {
        const CONTINUOUS: u32 = 0x80000000;
        const SYSTEM_REQUIRED: u32 = 1;
        const DISPLAY_REQUIRED: u32 = 2;
        let flags = CONTINUOUS | SYSTEM_REQUIRED | DISPLAY_REQUIRED;
        let old = unsafe { SetThreadExecutionState(flags) };
        if old == 0 {
            return false;
        }
        self.previous.get_or_insert(old | CONTINUOUS);
        true
    }
}

impl Drop for DisplayAwake {
    fn drop(&mut self) {
        if let Some(flags) = self.previous {
            unsafe { SetThreadExecutionState(flags) };
        }
    }
}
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
