use super::*;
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
