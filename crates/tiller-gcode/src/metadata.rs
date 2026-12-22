use std::io::{Read, Seek};

use serde::{Deserialize, Serialize};

use crate::{Bounds, GcodeError, Thumbnail};

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Metadata {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slicer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slicer_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimated_time: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer_count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer_height: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_layer_height: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object_height: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_total: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_weight_total: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_layer_bed_temp: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_layer_extr_temp: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_layer_bounds: Option<Bounds>,
}

pub fn read_metadata(_gcode: impl Read + Seek) -> Result<(Metadata, Vec<Thumbnail>), GcodeError> {
    Err(GcodeError::MetadataNotBuilt)
}
