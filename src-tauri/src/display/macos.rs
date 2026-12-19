use super::*;

extern "C" {
    fn pd_prevent_display_sleep(id: *mut u32) -> i32;
    fn pd_display_request_active(id: u32) -> bool;
    fn pd_refresh_playback(id: *mut u32) -> i32;
    fn IOPMAssertionRelease(id: u32) -> i32;
}

#[derive(Default)]
pub(crate) struct DisplayAwake {
    display: Option<u32>,
    playback: u32,
}

impl DisplayAwake {
    pub(crate) fn refresh(&mut self) -> bool {
        // SAFETY: IOKit copies the values and retains no references to Rust data.
        unsafe {
            if let Some(id) = self.display {
                if !pd_display_request_active(id) {
                    IOPMAssertionRelease(id);
                    self.display = None;
                }
            }
            if self.display.is_none() {
                let mut id = 0;
                if pd_prevent_display_sleep(&mut id) == 0 {
                    self.display = Some(id);
                }
            }
            // Reuse the in/out activity ID. macOS can replace it on renewal.
            let result = pd_refresh_playback(&mut self.playback);
            self.display.is_some() && result == 0
        }
    }
}

impl Drop for DisplayAwake {
    fn drop(&mut self) {
        // The short-lived activity may already have expired when the session ends.
        unsafe {
            if self.playback != 0 {
                IOPMAssertionRelease(self.playback);
            }
            if let Some(id) = self.display {
                IOPMAssertionRelease(id);
            }
        }
    }
}

pub type Display = Native;
impl VirtualDisplayHost for Display {
    fn mount(mut config: DisplayConfig) -> ResultOf<Self> {
        if config.hidpi
            && config.mode == crate::protocol::Mode::Extend
            && (!config.width.is_multiple_of(4) || !config.height.is_multiple_of(4))
        {
            return Err(Error::Message(
                "HiDPI requires dimensions divisible by four".into(),
            ));
        }
        if config.mode == crate::protocol::Mode::Mirror {
            config.hidpi = false
        }
        Self::new(config)
    }
    fn bounds(&self) -> Bounds {
        self.bounds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    extern "C" {
        fn IOPMAssertionCopyProperties(id: u32) -> *const c_void;
        fn CFRelease(value: *const c_void);
    }

    fn exists(id: u32) -> bool {
        // SAFETY: Copy returns null or a retained dictionary, released exactly once.
        unsafe {
            let properties = IOPMAssertionCopyProperties(id);
            if properties.is_null() {
                return false;
            }
            CFRelease(properties);
            true
        }
    }

    #[test]
    fn display_sleep_assertions_are_scoped_to_each_session() {
        let mut first = DisplayAwake::default();
        let mut second = DisplayAwake::default();
        assert!(first.refresh() && second.refresh());
        let ids = (first.display.unwrap(), second.display.unwrap());
        assert!(unsafe { pd_display_request_active(ids.0) });
        assert!(first.refresh());
        assert_eq!(first.display, Some(ids.0));
        assert!(exists(ids.0) && exists(ids.1));
        drop(first);
        assert!(!exists(ids.0) && exists(ids.1));
        drop(second);
        assert!(!exists(ids.1));
    }

    #[test]
    fn renews_a_lost_display_request() {
        let mut guard = DisplayAwake::default();
        assert!(guard.refresh());
        let id = guard.display.unwrap();
        assert_eq!(unsafe { IOPMAssertionRelease(id) }, 0);
        assert!(!exists(id));
        assert!(guard.refresh());
        assert!(unsafe { pd_display_request_active(guard.display.unwrap()) });
    }
}
