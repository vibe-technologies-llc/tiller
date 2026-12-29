use tiller_client::{
    Action, BedShape, Flatness, HeightScale, Measuring, MeshBlank, MeshDeed, MeshProfiles,
    MeshTable, ProbeWay, Session,
};

use super::common::{ShownBlank, counted, piece};
use crate::{PrinterProbeWay, ShownButton, ShownTone, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownMesh {
    pub blank: Option<ShownBlank>,
    pub name: Option<String>,
    pub is_old: bool,
    pub columns: Vec<String>,
    pub first_row: u32,
    pub total_rows: u32,
    pub rows: Vec<ShownMeshRow>,
    pub scale: Vec<String>,
    pub flatness: Option<ShownFlatness>,
    pub profiles: Vec<ShownProfile>,
    pub unsaved: Option<String>,
    pub save: ShownButton,
    pub clear: ShownButton,
    pub measure: Vec<ShownMeasure>,
    pub progress: Option<ShownProgress>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownMeshRow {
    pub name: String,
    pub heights: Vec<String>,
    pub shades: Vec<Option<u32>>,
    pub spoken: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownMeshReading {
    pub place: String,
    pub height: String,
    pub raw: String,
    pub spoken: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownFlatness {
    pub word: String,
    pub tone: ShownTone,
    pub headline: String,
    pub findings: Vec<String>,
    pub advice: String,
    pub rule: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownProfile {
    pub name: String,
    pub is_loaded: bool,
    pub range: Option<String>,
    pub load: ShownButton,
    pub remove: ShownButton,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownMeasure {
    pub way: PrinterProbeWay,
    pub name: String,
    pub button: ShownButton,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownProgress {
    pub words: String,
    pub share: Option<f64>,
}

impl ShownMesh {
    pub(crate) fn of(view: &View, first_row: u32, rows: u32) -> Self {
        let session = view.session;
        let shape = BedShape::of(session);
        let table = shape.as_ref().map(MeshTable::of);
        let profiles = MeshProfiles::of(session);
        let total = table.as_ref().map_or(0, |table| table.rows.len());
        let slice = piece(total, first_row, rows);

        let measure = ProbeWay::all_of(session.printer())
            .into_iter()
            .map(|way| ShownMeasure {
                way: way.into(),
                name: way.label().to_owned(),
                button: view.button(Action::Mesh(MeshDeed::Measure {
                    profile: MeshDeed::USUAL_PROFILE.to_owned(),
                    way,
                })),
            })
            .collect();

        Self {
            blank: MeshBlank::of(session)
                .map(|blank| ShownBlank::new(blank.title, blank.words, false)),
            name: shape.as_ref().map(|shape| shape.name.clone()),
            is_old: shape.as_ref().is_some_and(|shape| shape.is_old),
            columns: table.as_ref().map_or_default(|table| table.columns.clone()),
            first_row: counted(slice.start),
            total_rows: counted(total),
            rows: table.map_or_default(|table| {
                table
                    .rows
                    .into_iter()
                    .skip(slice.start)
                    .take(slice.len())
                    .map(|row| ShownMeshRow {
                        spoken: format!("y {}: {}", row.name, row.heights.join(", ")),
                        name: row.name,
                        heights: row.heights,
                        shades: row
                            .shades
                            .into_iter()
                            .map(|shade| shade.map(counted))
                            .collect(),
                    })
                    .collect()
            }),
            scale: shape.as_ref().map_or_default(|shape| {
                HeightScale::of(shape).marks().map(|mark| mark.label).into()
            }),
            flatness: shape
                .as_ref()
                .and_then(Flatness::of)
                .map(|flatness| ShownFlatness {
                    word: flatness.grade.word().to_owned(),
                    tone: flatness.grade.tone().into(),
                    headline: flatness.headline,
                    findings: flatness.findings,
                    advice: flatness.advice,
                    rule: Flatness::RULE.to_owned(),
                }),
            profiles: profiles
                .profiles
                .into_iter()
                .map(|profile| ShownProfile {
                    name: profile.name,
                    is_loaded: profile.is_loaded,
                    range: profile.range.map(|(_, words)| words),
                    load: view.button(profile.load),
                    remove: view.button(profile.remove),
                })
                .collect(),
            unsaved: profiles.unsaved,
            save: view.button(Action::SaveConfig),
            clear: view.button(Action::Mesh(MeshDeed::Clear)),
            measure,
            progress: Measuring::of(session).map(|measuring| ShownProgress {
                words: measuring.words,
                share: measuring.share,
            }),
        }
    }
}

impl ShownMeshReading {
    pub(crate) fn of(session: &Session, row: u32, column: u32) -> Option<Self> {
        let shape = BedShape::of(session)?;
        let row = usize::try_from(row).ok()?;
        let column = usize::try_from(column).ok()?;

        let from_front = shape.rows().checked_sub(1)?.checked_sub(row)?;
        let reading = shape.reading([column, from_front])?;

        Some(Self {
            spoken: reading.in_words(),
            place: reading.place,
            height: reading.height,
            raw: reading.raw,
        })
    }
}
