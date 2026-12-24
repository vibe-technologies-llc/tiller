use tiller_client::NetworkCameraForm;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterCameraText {
    Address,
    Name,
    User,
    Password,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownCameraFormField {
    pub slot: PrinterCameraText,
    pub label: String,
    pub example: String,
    pub is_secret: bool,
    pub problem: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownNetworkCameraForm {
    pub title: String,
    pub about: String,
    pub fields: Vec<ShownCameraFormField>,
    pub save_label: String,
    pub back_label: String,
    pub refused: Option<String>,
    pub is_waiting: bool,
    pub is_kept: bool,
}

impl ShownNetworkCameraForm {
    pub(crate) fn of(
        form: &NetworkCameraForm,
        refused: Option<String>,
        is_waiting: bool,
        is_kept: bool,
    ) -> Self {
        let field =
            |slot, label: &str, example: &str, problem: Option<String>| ShownCameraFormField {
                slot,
                label: label.to_owned(),
                example: example.to_owned(),
                is_secret: slot == PrinterCameraText::Password,
                problem,
            };

        Self {
            title: NetworkCameraForm::TITLE.to_owned(),
            about: NetworkCameraForm::ABOUT.to_owned(),
            fields: vec![
                field(
                    PrinterCameraText::Address,
                    NetworkCameraForm::ADDRESS,
                    NetworkCameraForm::ADDRESS_EXAMPLE,
                    form.address_problem(),
                ),
                field(
                    PrinterCameraText::Name,
                    NetworkCameraForm::NAME,
                    NetworkCameraForm::NAME_EXAMPLE,
                    form.name_problem(),
                ),
                field(PrinterCameraText::User, NetworkCameraForm::USER, "", None),
                field(
                    PrinterCameraText::Password,
                    NetworkCameraForm::PASSWORD,
                    "",
                    None,
                ),
            ],
            save_label: NetworkCameraForm::SAVE.to_owned(),
            back_label: NetworkCameraForm::BACK.to_owned(),
            refused,
            is_waiting,
            is_kept,
        }
    }
}
