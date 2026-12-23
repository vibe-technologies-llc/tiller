use crate::{Access, Permissions};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    Open(Access),
    Git,
    Reserved(String),
    Scratch,
    Outside,
}

impl Standing {
    pub fn permissions(&self, folder: Access) -> Permissions {
        match self {
            Self::Open(access) => access.limited_to(folder).into(),
            Self::Git | Self::Reserved(_) | Self::Scratch | Self::Outside => Permissions::Nothing,
        }
    }
}
