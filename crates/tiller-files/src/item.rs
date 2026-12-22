use std::{io, os::fd::AsFd};

use rustix::fs::{Stat, fstatvfs};

use crate::Access;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Permissions {
    ReadWrite,
    Read,
    #[default]
    Nothing,
}

impl From<Access> for Permissions {
    fn from(access: Access) -> Self {
        match access {
            Access::ReadOnly => Self::Read,
            Access::ReadWrite => Self::ReadWrite,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ItemInfo {
    pub modified: f64,
    pub size: u64,
    pub permissions: Permissions,
}

impl ItemInfo {
    pub(crate) fn of(stat: &Stat, permissions: Permissions) -> Self {
        Self {
            modified: seconds(stat),
            size: u64::try_from(stat.st_size).unwrap_or_default(),
            permissions,
        }
    }
}

#[allow(clippy::cast_precision_loss)]
fn seconds(stat: &Stat) -> f64 {
    stat.st_mtime as f64 + stat.st_mtime_nsec as f64 / 1e9
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiskUse {
    pub total: u64,
    pub used: u64,
    pub free: u64,
}

impl DiskUse {
    pub(crate) fn around(folder: impl AsFd) -> io::Result<Self> {
        let disk = fstatvfs(folder)?;
        let used = disk.f_blocks.saturating_sub(disk.f_bfree);

        Ok(Self {
            total: disk.f_blocks.saturating_mul(disk.f_frsize),
            used: used.saturating_mul(disk.f_frsize),
            free: disk.f_bavail.saturating_mul(disk.f_frsize),
        })
    }
}
