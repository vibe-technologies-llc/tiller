use tiller_client::Tone;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum ShownTone {
    Quiet,
    Good,
    Warning,
    Danger,
}

impl From<Tone> for ShownTone {
    fn from(tone: Tone) -> Self {
        match tone {
            Tone::Quiet => Self::Quiet,
            Tone::Good => Self::Good,
            Tone::Warning => Self::Warning,
            Tone::Danger => Self::Danger,
        }
    }
}
