use tiller_client::PresetForm;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterPresetText {
    Name,
    Heater { heater: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownPresetHeater {
    pub slot: PrinterPresetText,
    pub label: String,
    pub example: String,
    pub problem: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownPresetForm {
    pub title: String,
    pub about: String,
    pub name_label: String,
    pub name_example: String,
    pub heaters: Vec<ShownPresetHeater>,
    pub save_label: String,
    pub back_label: String,
    pub refused: Option<String>,
    pub is_waiting: bool,
    pub is_kept: bool,
}

impl ShownPresetForm {
    pub(crate) fn of(
        form: &PresetForm,
        refused: Option<String>,
        is_waiting: bool,
        is_kept: bool,
    ) -> Self {
        let heaters = (0..form.heaters().len())
            .map(|index| {
                let heater = u32::try_from(index).unwrap_or(u32::MAX);

                ShownPresetHeater {
                    slot: PrinterPresetText::Heater { heater },
                    label: form.label_of_heater(index),
                    example: PresetForm::LEFT_ALONE.to_owned(),
                    problem: form.target_problem(index),
                }
            })
            .collect();

        Self {
            title: form.title().to_owned(),
            about: PresetForm::ABOUT.to_owned(),
            name_label: PresetForm::NAME.to_owned(),
            name_example: PresetForm::NAME_EXAMPLE.to_owned(),
            heaters,
            save_label: PresetForm::SAVE.to_owned(),
            back_label: PresetForm::BACK.to_owned(),
            refused,
            is_waiting,
            is_kept,
        }
    }
}
