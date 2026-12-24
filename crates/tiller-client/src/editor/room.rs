#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditorRoom {
    #[default]
    Computer,
    Browser,
    Phone,
}

const MEBIBYTE: usize = 1024 * 1024;

impl EditorRoom {
    pub fn for_a_text(self) -> usize {
        MEBIBYTE
            * match self {
                Self::Computer => 1024,
                Self::Browser => 256,
                Self::Phone => 64,
            }
    }

    pub(super) fn to_undo(self) -> usize {
        MEBIBYTE
            * match self {
                Self::Computer => 1024,
                Self::Browser => 256,
                Self::Phone => 32,
            }
    }

    pub(super) fn checked_whole_unasked(self) -> usize {
        MEBIBYTE
            * match self {
                Self::Computer => 4,
                Self::Browser | Self::Phone => 1,
            }
    }

    pub(super) fn takes(self) -> &'static str {
        match self {
            Self::Computer => "This app edits files of up to 1 GB",

            Self::Browser => {
                "A browser edits files of up to 268 MB. The desktop app takes larger ones"
            }

            Self::Phone => {
                "A phone or tablet edits files of up to 67 MB. The desktop app takes larger ones"
            }
        }
    }
}
