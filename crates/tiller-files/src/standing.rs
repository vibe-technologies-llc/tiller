use std::ffi::OsStr;

use crate::{Access, Permissions};

pub const GIT: &str = ".git";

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

pub fn is_git(name: &OsStr) -> bool {
    name.eq_ignore_ascii_case(GIT)
}
