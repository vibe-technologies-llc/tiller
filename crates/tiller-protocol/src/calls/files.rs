use serde::{Deserialize, Deserializer, Serialize};

use crate::{Call, Secret};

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
    #[serde(
        flatten,
        deserialize_with = "none_without_a_field",
        skip_serializing_if = "Option::is_none"
    )]
    pub gcode: Option<Box<GcodeDetails>>,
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
pub struct PackFiles {
    pub items: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct PackedFiles {
    pub path: Secret,
    pub filename: String,
}

impl Call for PackFiles {
    const METHOD: &'static str = "tiller.files.pack";

    type Reply = PackedFiles;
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

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ParsingError {
    pub field: String,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct LayerBounds {
    pub minimum: [f64; 2],
    pub maximum: [f64; 2],
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ThumbnailInfo {
    pub width: u32,
    pub height: u32,
    pub size: u64,
    pub relative_path: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct GcodeDetails {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uuid: Option<String>,
    pub file_processors: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slicer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slicer_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gcode_start_byte: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gcode_end_byte: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object_height: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimated_time: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nozzle_diameter: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer_height: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_layer_height: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_layer_extr_temp: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_layer_bed_temp: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chamber_temp: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_colors: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extruder_colors: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_temps: Option<Vec<u32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_total: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_change_count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_weight_total: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_weights: Option<Vec<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub printer_vendor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub printer_model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub printer_variant: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mmu_print: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub referenced_tools: Option<Vec<u32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer_count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_layer_bounds: Option<LayerBounds>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_layer_bounds_without_tower: Option<LayerBounds>,
    pub parsing_errors: Vec<ParsingError>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub thumbnails: Vec<ThumbnailInfo>,
    pub print_start_time: Option<f64>,
    pub job_id: Option<String>,
}

fn none_without_a_field<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Box<GcodeDetails>>, D::Error> {
    let details = GcodeDetails::deserialize(deserializer)?;

    Ok((details != GcodeDetails::default()).then(|| Box::new(details)))
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct GcodeMetadata {
    pub filename: String,
    pub size: u64,
    pub modified: f64,
    #[serde(flatten)]
    pub details: GcodeDetails,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GetMetadata {
    pub filename: String,
}

impl Call for GetMetadata {
    const METHOD: &'static str = "server.files.metadata";

    type Reply = GcodeMetadata;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ScanMetadata {
    pub filename: String,
}

impl Call for ScanMetadata {
    const METHOD: &'static str = "server.files.metascan";

    type Reply = GcodeMetadata;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ListThumbnails {
    pub filename: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ThumbnailDetails {
    pub width: u32,
    pub height: u32,
    pub size: u64,
    pub thumbnail_path: String,
}

impl Call for ListThumbnails {
    const METHOD: &'static str = "server.files.thumbnails";

    type Reply = Vec<ThumbnailDetails>;
}
