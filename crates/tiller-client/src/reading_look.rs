#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ReadingLook {
    #[default]
    Due,
    UnderWay {
        is_outdated: bool,
    },
    Done,
}

impl ReadingLook {
    pub fn begin(&mut self) -> bool {
        let is_due = *self == Self::Due;

        if is_due {
            *self = Self::UnderWay { is_outdated: false };
        }

        is_due
    }

    pub fn end(&mut self) {
        *self = match self {
            Self::UnderWay { is_outdated: true } | Self::Due => Self::Due,
            Self::UnderWay { is_outdated: false } | Self::Done => Self::Done,
        };
    }

    pub fn again(&mut self) {
        *self = match self {
            Self::UnderWay { .. } => Self::UnderWay { is_outdated: true },
            Self::Due | Self::Done => Self::Due,
        };
    }
}
