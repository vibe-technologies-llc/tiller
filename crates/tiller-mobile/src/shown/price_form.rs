use tiller_client::PriceForm;

use super::common::counted;

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownPriceField {
    pub material: String,
    pub problem: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownPriceForm {
    pub title: String,
    pub about: String,
    pub sign_label: String,
    pub sign_example: String,
    pub sign_problem: Option<String>,
    pub written_label: String,
    pub styles: Vec<String>,
    pub style: u32,
    pub per_kilogram_label: String,
    pub no_price_example: String,
    pub materials: Vec<ShownPriceField>,
    pub save_label: String,
    pub back_label: String,
    pub refused: Option<String>,
    pub is_waiting: bool,
    pub is_kept: bool,
}

impl ShownPriceForm {
    pub(crate) fn of(
        form: &PriceForm,
        refused: Option<String>,
        is_waiting: bool,
        is_kept: bool,
    ) -> Self {
        let materials = form
            .materials()
            .enumerate()
            .map(|(index, material)| ShownPriceField {
                material: material.to_owned(),
                problem: form.price_problem(index),
            })
            .collect();

        Self {
            title: PriceForm::TITLE.to_owned(),
            about: PriceForm::ABOUT.to_owned(),
            sign_label: PriceForm::SIGN.to_owned(),
            sign_example: PriceForm::SIGN_EXAMPLE.to_owned(),
            sign_problem: form.sign_problem(),
            written_label: PriceForm::WRITTEN.to_owned(),
            styles: form.styles(),
            style: counted(form.style()),
            per_kilogram_label: PriceForm::PER_KILOGRAM.to_owned(),
            no_price_example: PriceForm::NO_PRICE.to_owned(),
            materials,
            save_label: PriceForm::SAVE.to_owned(),
            back_label: PriceForm::BACK.to_owned(),
            refused,
            is_waiting,
            is_kept,
        }
    }
}
