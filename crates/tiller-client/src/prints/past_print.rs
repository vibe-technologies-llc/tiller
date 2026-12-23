use std::{collections::BTreeMap, time::Duration};

use serde_json::Value;
use tiller_protocol::calls::{
    files::GcodeDetails,
    history::{AuxiliaryField, HistoryJob},
};

use super::Outcome;
use crate::{Action, picture, prices::key_of, printer::file_name};

const MODIFIED: &str = "modified";
const SIZE: &str = "size";
const TRUSTED_WITHOUT_A_NAME: &str = "_TRUSTED_USER_";
const HOLDER_OF_THE_KEY: &str = "_API_KEY_USER_";
const AN_APP_WITH_THE_KEY: &str = "An app with the API key";
const BETWEEN_NAMES: [char; 2] = [';', ','];
const AROUND_NAMES: [char; 4] = ['[', ']', '"', ' '];

#[derive(Clone, Debug, PartialEq)]
pub struct PastPrint {
    pub id: String,
    pub file: String,
    pub started_by: Option<String>,
    pub outcome: Outcome,
    pub began: Duration,
    pub ended: Option<Duration>,
    pub printed_for: Duration,
    pub took: Duration,
    pub filament: f64,
    pub is_file_there: bool,
    pub size: Option<u64>,
    pub details: GcodeDetails,
    pub auxiliary: Vec<AuxiliaryField>,
    pub(super) modified: Option<f64>,
    searched: String,
}

impl PastPrint {
    pub fn name(&self) -> &str {
        file_name(&self.file)
    }

    pub fn folder(&self) -> &str {
        self.file.rsplit_once('/').map_or("", |(folder, _)| folder)
    }

    pub fn is_under_way(&self) -> bool {
        self.outcome == Outcome::UnderWay
    }

    pub fn material(&self) -> Option<String> {
        let mut used: Vec<_> = self.used().into_iter().map(|(kind, _)| kind).collect();

        used.sort_by_cached_key(|kind| (key_of(kind), *kind));
        used.dedup_by_key(|kind| key_of(kind));
        (!used.is_empty()).then(|| used.join(" + "))
    }

    pub(crate) fn materials(&self) -> BTreeMap<String, Option<f64>> {
        let used = self.used();
        let whole: Option<f64> = used.iter().map(|(_, weight)| *weight).sum();

        let mut shares = BTreeMap::new();

        for (kind, weight) in used {
            let share = weight.zip(whole).map(|(weight, whole)| weight / whole);

            shares
                .entry(key_of(kind))
                .and_modify(|known: &mut Option<f64>| {
                    *known = known.zip(share).map(|(known, share)| known + share);
                })
                .or_insert(share);
        }

        shares
    }

    fn used(&self) -> Vec<(&str, Option<f64>)> {
        let kinds = names_in(self.details.filament_type.as_deref().unwrap_or_default());
        let weights = self.details.filament_weights.as_deref().unwrap_or_default();

        let tells_what_was_used =
            weights.len() == kinds.len() && weights.iter().any(|weight| *weight > 0.0);

        if !tells_what_was_used {
            return kinds.into_iter().map(|kind| (kind, None)).collect();
        }

        kinds
            .into_iter()
            .zip(weights)
            .filter(|(_, weight)| **weight > 0.0)
            .map(|(kind, weight)| (kind, Some(*weight)))
            .collect()
    }

    pub fn filament_name(&self) -> Option<String> {
        let mut names = names_in(self.details.filament_name.as_deref()?);

        names.dedup();
        (!names.is_empty()).then(|| names.join(", "))
    }

    pub fn picture(&self, pixels: u32) -> Option<String> {
        if !self.is_file_there {
            return None;
        }

        picture::choose(
            &self.details.thumbnails,
            self.modified,
            self.folder(),
            pixels,
        )
    }

    pub fn deletion(&self) -> Action {
        Action::DeletePrint {
            id: self.id.clone(),
            name: self.name().to_owned(),
        }
    }

    pub(super) fn has(&self, words: &[String]) -> bool {
        words.iter().all(|word| self.searched.contains(word))
    }
}

impl From<HistoryJob> for PastPrint {
    fn from(job: HistoryJob) -> Self {
        let details = job.details();

        let mut print = Self {
            outcome: job.status.into(),
            began: span(job.start_time),
            ended: job.end_time.map(span),
            printed_for: span(job.print_duration),
            took: span(job.total_duration),
            filament: length(job.filament_used),
            is_file_there: job.exists,
            size: job.metadata.get(SIZE).and_then(Value::as_u64),
            modified: job.metadata.get(MODIFIED).and_then(Value::as_f64),
            id: job.job_id,
            file: job.filename,
            started_by: job.user.and_then(starter),
            auxiliary: job.auxiliary_data,
            details,
            searched: String::new(),
        };

        print.searched = [
            Some(print.file.as_str()),
            print.material().as_deref(),
            print.filament_name().as_deref(),
            print.details.slicer.as_deref(),
            print.started_by.as_deref(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n")
        .to_lowercase();
        print
    }
}

fn starter(user: String) -> Option<String> {
    match user.as_str() {
        TRUSTED_WITHOUT_A_NAME => None,
        HOLDER_OF_THE_KEY => Some(AN_APP_WITH_THE_KEY.to_owned()),
        _ => Some(user),
    }
}

fn names_in(text: &str) -> Vec<&str> {
    let is_a_list = text.starts_with('[');
    let parts: Vec<_> = if is_a_list {
        text.split("\",").collect()
    } else {
        text.split(BETWEEN_NAMES).collect()
    };

    parts
        .into_iter()
        .map(|name| name.trim_matches(AROUND_NAMES))
        .filter(|name| !name.is_empty())
        .collect()
}

fn span(seconds: f64) -> Duration {
    Duration::try_from_secs_f64(seconds).unwrap_or_default()
}

fn length(millimetres: f64) -> f64 {
    if millimetres.is_finite() {
        millimetres.max(0.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn made_of(metadata: &Value) -> PastPrint {
        let job: HistoryJob = serde_json::from_value(json!({
            "job_id": "00001A",
            "filename": "parts/Bracket.gcode",
            "exists": true,
            "status": "completed",
            "start_time": 1.0,
            "end_time": null,
            "print_duration": -1.0,
            "total_duration": 2.0,
            "filament_used": -0.5,
            "metadata": metadata
        }))
        .unwrap();

        job.into()
    }

    #[test]
    fn a_material_is_named_once_and_only_where_it_was_used() {
        let named = |metadata: Value| made_of(&metadata).material();

        assert_eq!(
            named(json!({"filament_type": "PLA"})).as_deref(),
            Some("PLA")
        );
        assert_eq!(
            named(json!({"filament_type": "PLA;PETG;PLA"})).as_deref(),
            Some("PETG + PLA")
        );
        assert_eq!(
            named(json!({
                "filament_type": r#"["PLA","PETG"]"#,
                "filament_weights": [0.0, 12.5]
            }))
            .as_deref(),
            Some("PETG")
        );
        assert_eq!(
            named(json!({"filament_type": "pla;PETG;PLA"})).as_deref(),
            Some("PETG + PLA")
        );
        assert_eq!(named(json!({"filament_type": ""})), None);
        assert_eq!(named(json!({})), None);
    }

    #[test]
    fn each_material_has_the_share_the_slicer_tells_of_all_its_tools() {
        let shares = |metadata: Value| made_of(&metadata).materials();

        assert_eq!(
            shares(json!({
                "filament_type": "PLA;PETG;pla;ABS",
                "filament_weights": [10.0, 20.0, 10.0, 0.0]
            })),
            BTreeMap::from([
                ("PETG".to_owned(), Some(0.5)),
                ("PLA".to_owned(), Some(0.5))
            ])
        );
        assert_eq!(
            shares(json!({"filament_type": "PLA;PETG", "filament_weights": [30.0]})),
            BTreeMap::from([("PETG".to_owned(), None), ("PLA".to_owned(), None)])
        );
        assert_eq!(shares(json!({})), BTreeMap::new());
    }

    #[test]
    fn names_of_filaments_may_hold_what_separates_others() {
        let print = made_of(&json!({
            "filament_name": r#"["Generic PLA; matte","Generic PETG"]"#
        }));

        assert_eq!(
            print.filament_name().as_deref(),
            Some("Generic PLA; matte, Generic PETG")
        );
    }

    #[test]
    fn the_names_moonraker_gives_to_nobody_are_not_shown() {
        let by = |user: &str| starter(user.to_owned());

        assert_eq!(by("_TRUSTED_USER_"), None);
        assert_eq!(by("_API_KEY_USER_").as_deref(), Some(AN_APP_WITH_THE_KEY));
        assert_eq!(by("ada").as_deref(), Some("ada"));
    }

    #[test]
    fn numbers_that_make_no_sense_count_as_nothing() {
        let print = made_of(&json!({}));

        assert_eq!(print.printed_for, Duration::ZERO);
        assert!(print.filament.abs() < f64::EPSILON);
    }

    #[test]
    fn a_print_whose_file_is_gone_has_no_picture() {
        let thumbnails = json!({"thumbnails": [
            {"width": 300, "height": 300, "size": 100, "relative_path": ".thumbs/a.png"}
        ]});
        let there = made_of(&thumbnails);
        let gone = PastPrint {
            is_file_there: false,
            ..there.clone()
        };

        assert_eq!(
            there.picture(100).as_deref(),
            Some("/server/files/gcodes/parts/.thumbs/a.png")
        );
        assert_eq!(gone.picture(100), None);
    }
}
