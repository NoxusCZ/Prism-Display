use super::*;

extern "C" {
    fn pd_prevent_display_sleep(id: *mut u32) -> i32;
    fn IOPMAssertionRelease(id: u32) -> i32;
}

/// One assertion per active session. Never change the user's power settings.
pub(crate) struct DisplayAwake(u32);

impl DisplayAwake {
    pub(crate) fn acquire() -> Option<Self> {
        let mut id = 0;
        // SAFETY: IOKit writes a single assertion ID and does not retain the pointer.
        let result = unsafe { pd_prevent_display_sleep(&mut id) };
        if result != 0 {
            eprintln!("macOS refused display sleep prevention ({result:#x})");
            return None;
        }
        Some(Self(id))
    }
}

impl Drop for DisplayAwake {
    fn drop(&mut self) {
        // SAFETY: Only a successful acquisition creates this non-cloneable owner.
        let result = unsafe { IOPMAssertionRelease(self.0) };
        if result != 0 {
            eprintln!("macOS failed to release display sleep prevention ({result:#x})");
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
        let first = DisplayAwake::acquire().expect("first assertion");
        let second = DisplayAwake::acquire().expect("second assertion");
        let ids = (first.0, second.0);
        assert!(exists(ids.0) && exists(ids.1));
        drop(first);
        assert!(!exists(ids.0) && exists(ids.1));
        drop(second);
        assert!(!exists(ids.1));
    }
}
