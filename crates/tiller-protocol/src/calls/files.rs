use serde::{Deserialize, Serialize};

use crate::Call;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub enum Permissions {
    #[serde(rename = "rw")]
    ReadWrite,
    #[serde(rename = "r")]
    Read,
    #[default]
    #[serde(rename = "")]
    Nothing,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct ListFiles {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct ListedFile {
    pub path: String,
    pub modified: f64,
    pub size: u64,
    pub permissions: Permissions,
}

impl Call for ListFiles {
    const METHOD: &'static str = "server.files.list";

    type Reply = Vec<ListedFile>;
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct ListRoots {}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct FileRoot {
    pub name: String,
    pub path: String,
    pub permissions: Permissions,
}

impl Call for ListRoots {
    const METHOD: &'static str = "server.files.roots";

    type Reply = Vec<FileRoot>;
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct GetDirectory {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default)]
    pub extended: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Directory {
    pub dirs: Vec<DirectoryEntry>,
    pub files: Vec<FileEntry>,
    pub disk_usage: DiskUsage,
    pub root_info: RootInfo,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct DirectoryEntry {
    pub modified: f64,
    pub size: u64,
    pub permissions: Permissions,
    pub dirname: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct FileEntry {
    pub modified: f64,
    pub size: u64,
    pub permissions: Permissions,
    pub filename: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct DiskUsage {
    pub total: u64,
    pub used: u64,
    pub free: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct RootInfo {
    pub name: String,
    pub permissions: Permissions,
}

impl Call for GetDirectory {
    const METHOD: &'static str = "server.files.get_directory";

    type Reply = Directory;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileAction {
    CreateFile,
    CreateDir,
    DeleteFile,
    DeleteDir,
    MoveFile,
    MoveDir,
    ModifyFile,
    RootUpdate,
    ZipFiles,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct ChangedItem {
    pub root: String,
    pub path: String,
    pub modified: f64,
    pub size: u64,
    pub permissions: Permissions,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct SourceItem {
    pub root: String,
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct FileChange {
    pub action: FileAction,
    pub item: ChangedItem,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_item: Option<SourceItem>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CreateDirectory {
    pub path: String,
}

impl Call for CreateDirectory {
    const METHOD: &'static str = "server.files.post_directory";

    type Reply = FileChange;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DeleteDirectory {
    pub path: String,
    #[serde(default)]
    pub force: bool,
}

impl Call for DeleteDirectory {
    const METHOD: &'static str = "server.files.delete_directory";

    type Reply = FileChange;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct MoveFile {
    pub source: String,
    pub dest: String,
}

impl Call for MoveFile {
    const METHOD: &'static str = "server.files.move";

    type Reply = FileChange;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CopyFile {
    pub source: String,
    pub dest: String,
}

impl Call for CopyFile {
    const METHOD: &'static str = "server.files.copy";

    type Reply = FileChange;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ZipFiles {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dest: Option<String>,
    pub items: Vec<String>,
    #[serde(default)]
    pub store_only: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Zipped {
    pub destination: ChangedItem,
    pub action: FileAction,
}

impl Call for ZipFiles {
    const METHOD: &'static str = "server.files.zip";

    type Reply = Zipped;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DeleteFile {
    pub path: String,
}

impl Call for DeleteFile {
    const METHOD: &'static str = "server.files.delete_file";

    type Reply = FileChange;
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Uploaded {
    pub item: ChangedItem,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub print_started: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub print_queued: Option<bool>,
    pub action: FileAction,
}
