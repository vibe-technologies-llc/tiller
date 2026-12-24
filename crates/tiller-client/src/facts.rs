use tiller_protocol::calls::files::GcodeDetails;

use crate::{Degrees, format, material};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub title: &'static str,
    pub facts: Vec<(String, String)>,
}

pub(crate) struct Facts(pub(crate) Vec<(String, String)>);

impl Facts {
    pub fn new() -> Self {
        Self(Vec::new())
    }

    pub fn add(&mut self, label: &str, value: impl Into<String>) {
        self.0.push((label.to_owned(), value.into()));
    }

    pub fn add_if<T>(&mut self, label: &str, value: Option<T>, shown: impl FnOnce(T) -> String) {
        if let Some(value) = value {
            self.add(label, shown(value));
        }
    }

    pub fn add_the_material(&mut self, details: &GcodeDetails) {
        self.add_if("Material", material::kinds(details), |kinds| kinds);
        self.add_if("Filament", material::names(details), |names| names);
        self.add_if("Changes", details.filament_change_count, |count| {
            count.to_string()
        });
    }

    pub fn add_the_slicer(&mut self, details: &GcodeDetails) {
        let printer = [&details.printer_model, &details.printer_variant]
            .into_iter()
            .flatten()
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");

        self.add_if(
            "Slicer",
            details.slicer.as_deref(),
            |slicer| match &details.slicer_version {
                Some(version) => format!("{slicer} {version}"),
                None => slicer.to_owned(),
            },
        );
        self.add_if(
            "Sliced for",
            (!printer.is_empty()).then_some(printer),
            |name| name,
        );
    }
}

pub(crate) fn slicer_settings(details: &GcodeDetails, degrees: Degrees) -> Vec<(String, String)> {
    let mut facts = Facts::new();
    let warmth = |celsius| degrees.target(Some(celsius));

    facts.add_if("Nozzle, first layer", details.first_layer_extr_temp, warmth);
    facts.add_if("Bed, first layer", details.first_layer_bed_temp, warmth);
    facts.add_if("Chamber", details.chamber_temp, warmth);
    facts.add_if("Layers", details.layer_count, |count| count.to_string());
    facts.add_if("Layer height", details.layer_height, millimetres);
    facts.add_if("First layer", details.first_layer_height, millimetres);
    facts.add_if("Height", details.object_height, millimetres);
    facts.add_if("Nozzle", details.nozzle_diameter, millimetres);
    facts.0
}

pub(crate) fn millimetres(length: f64) -> String {
    format!("{} mm", format::position(length))
}
