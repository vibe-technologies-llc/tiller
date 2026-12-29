use tiller_client::PrintImport;

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownPrintImport {
    pub title: String,
    pub about: String,
    pub address_label: String,
    pub address_example: String,
    pub address_help: String,
    pub api_key_label: String,
    pub api_key_help: String,
    pub send_label: String,
    pub back_label: String,
    pub close_label: String,
    pub problem: Option<String>,
    pub came: Option<Vec<String>>,
    pub is_waiting: bool,
}

impl ShownPrintImport {
    pub(crate) fn of(problem: Option<String>, came: Option<Vec<String>>, is_waiting: bool) -> Self {
        Self {
            title: PrintImport::TITLE.to_owned(),
            about: PrintImport::ABOUT.to_owned(),
            address_label: PrintImport::ADDRESS.to_owned(),
            address_example: PrintImport::ADDRESS_EXAMPLE.to_owned(),
            address_help: PrintImport::ADDRESS_HELP.to_owned(),
            api_key_label: PrintImport::API_KEY.to_owned(),
            api_key_help: PrintImport::API_KEY_HELP.to_owned(),
            send_label: PrintImport::SEND.to_owned(),
            back_label: PrintImport::BACK.to_owned(),
            close_label: PrintImport::CLOSE.to_owned(),
            problem,
            came,
            is_waiting,
        }
    }
}
