use tiller_protocol::calls::macros::KampSetting;

use super::{
    settings::{Setting, Values, blob},
    standing::View,
};
use crate::klipper_config::Section;

const SETTINGS: &str = "_KAMP_SETTINGS";
const LINE_PURGE: &str = "LINE_PURGE";
const VORON_PURGE: &str = "VORON_PURGE";
const OURS: [(&str, &str); 5] = [
    ("purge_amount", "length_mm"),
    ("flow_rate", "flow_mm3_per_s"),
    ("purge_height", "height_mm"),
    ("purge_margin", "margin_mm"),
    ("tip_distance", "tip_distance_mm"),
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kamp {
    pub told: Vec<KampSetting>,
    pub values: Values,
}

impl Kamp {
    pub fn read(
        view: View<'_>,
        settings: &[Setting],
        start_commands: &[String],
        is_set_elsewhere: &dyn Fn(&str) -> bool,
    ) -> Self {
        let mut kamp = Self::default();
        let kept = view.macro_called(SETTINGS).map(|(_, section)| section);

        for (name, value) in kept.iter().flat_map(Section::variables) {
            let becomes = OURS
                .into_iter()
                .find(|(theirs, _)| *theirs == name)
                .and_then(|(_, ours)| settings.iter().find(|setting| setting.variable == ours));

            let words = match becomes {
                None => without_a_counterpart(name, &value).to_owned(),

                Some(setting) => match setting.read(&value) {
                    Some(read) => {
                        kamp.values.insert(setting.variable, read);
                        moved_to(setting.variable, is_set_elsewhere)
                    }

                    None => format!(
                        "{} does not take {value}, so that stays as it is.",
                        setting.variable
                    ),
                },
            };

            kamp.told.push(KampSetting {
                becomes: becomes.map(|setting| setting.variable.to_owned()),
                name: name.to_owned(),
                value,
                words,
            });
        }

        let is_called = |name: &str| start_commands.iter().any(|command| command == name);
        let draws_a_blob = is_called(VORON_PURGE)
            || (view.has_macro(VORON_PURGE)
                && !view.has_macro(LINE_PURGE)
                && !is_called(LINE_PURGE));

        if draws_a_blob {
            let (style, value) = blob();

            kamp.values.insert(style, value);
            kamp.told.push(KampSetting {
                name: VORON_PURGE.to_owned(),
                value: String::new(),
                becomes: Some(style.to_owned()),
                words: moved_to(style, is_set_elsewhere),
            });
        }

        kamp
    }
}

fn moved_to(variable: &str, is_set_elsewhere: &dyn Fn(&str) -> bool) -> String {
    if is_set_elsewhere(variable) {
        format!(
            "This is {variable} of TILLER_PURGE. `[purge]` in tiller.toml sets that too, and wins \
             in every print tillerd starts."
        )
    } else {
        format!("This is {variable} of TILLER_PURGE.")
    }
}

fn without_a_counterpart(name: &str, value: &str) -> &'static str {
    let is_off = value.parse::<f64>().map_or_else(
        |_| value.eq_ignore_ascii_case("false"),
        |number| number == 0.0,
    );

    match name {
        "mesh_margin" if is_off => "TILLER_MESH takes adaptive_margin of [bed_mesh] instead.",

        "mesh_margin" => {
            "TILLER_MESH takes adaptive_margin of [bed_mesh] instead: write this number there."
        }

        "fuzz_amount" => "TILLER_MESH does not shift its points.",
        "probe_dock_enable" if is_off => "TILLER_MESH attaches no probe by itself either.",

        "probe_dock_enable" | "attach_macro" | "detach_macro" => {
            "TILLER_MESH attaches no probe by itself. If yours docks, call its macros before and \
             after TILLER_MESH."
        }

        "smart_park_height" => "TILLER_PARK waits 2 mm above where the purge begins.",
        "verbose_enable" => "TILLER_PURGE, TILLER_PARK and TILLER_MESH always say what they do.",
        _ => "This has no counterpart.",
    }
}
