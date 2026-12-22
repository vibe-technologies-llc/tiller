use crate::{Access, Permissions};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing<'a> {
    Open(Access),
    Git,
    Reserved(&'a str),
    Scratch,
    Outside,
}

impl Standing<'_> {
    pub fn permissions(self, folder: Access) -> Permissions {
        match self {
            Self::Open(access) => access.limited_to(folder).into(),
            Self::Git | Self::Reserved(_) | Self::Scratch | Self::Outside => Permissions::Nothing,
        }
    }
}
