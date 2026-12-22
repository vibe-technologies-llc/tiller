use tiller_protocol::KlippyState;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Klippy {
    pub state: KlippyState,
    pub message: String,
}

impl Klippy {
    pub fn headline(&self) -> &'static str {
        match self.state {
            KlippyState::Ready => "Klipper is ready",
            KlippyState::Startup => "Klipper is starting",
            KlippyState::Shutdown => "Klipper has shut down",
            KlippyState::Error => "Klipper reports an error",
            KlippyState::Disconnected => "Klipper is not running",
        }
    }
}
