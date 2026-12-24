use std::fmt::{self, Debug, Formatter};

use tiller_client::{
    Phone, QrCode, ReceiverCode, ReceiverForm, ReceiverRow, ReceiverText, ShownReceivers, ShownTest,
};

use crate::{ShownButton, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownReceiversCard {
    pub title: String,
    pub about: String,
    pub rows: Vec<ShownReceiver>,
    pub nothing: Option<String>,
    pub problem: Option<String>,
    pub try_again_label: String,
    pub set_up: ShownButton,
    pub another_label: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownReceiver {
    pub id: String,
    pub name: String,
    pub service: String,
    pub leads_to: String,
    pub words: String,
    pub is_on: bool,
    pub switch: ShownButton,
    pub test: ShownButton,
    pub change_label: String,
    pub remove: ShownButton,
    pub tested: Option<ShownReceiverTest>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownReceiverTest {
    pub words: String,
    pub is_under_way: bool,
    pub is_trouble: bool,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterReceiverText {
    Name,
    Address,
    Token,
    To,
    Shares,
    From,
    Until,
    Opens,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownReceiverField {
    pub slot: PrinterReceiverText,
    pub label: String,
    pub example: String,
    pub is_secret: bool,
    pub help: Option<String>,
    pub problem: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownReceiverEvent {
    pub label: String,
    pub is_on: bool,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownReceiverForm {
    pub title: String,
    pub service_label: String,
    pub services: Option<Vec<String>>,
    pub service: u32,
    pub fields: Vec<ShownReceiverField>,
    pub events_label: String,
    pub events: Vec<ShownReceiverEvent>,
    pub shares: Option<ShownReceiverField>,
    pub quiet_label: String,
    pub is_quiet: bool,
    pub quiet_fields: Vec<ShownReceiverField>,
    pub quiet_help: Option<String>,
    pub picture_label: String,
    pub pictures: Vec<String>,
    pub picture: u32,
    pub picture_help: String,
    pub opens: ShownReceiverField,
    pub save_label: String,
    pub back_label: String,
    pub refused: Option<String>,
    pub is_waiting: bool,
    pub is_kept: bool,
}

#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct ShownQrCode {
    pub side: u32,
    pub dark: Vec<bool>,
}

#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct ShownCodePhone {
    pub name: String,
    pub words: String,
    pub opens: String,
    pub picture: Option<ShownQrCode>,
}

#[derive(Clone, PartialEq, uniffi::Record)]
pub struct ShownReceiverCode {
    pub title: String,
    pub install: String,
    pub phone_label: String,
    pub android: ShownCodePhone,
    pub iphone: ShownCodePhone,
    pub open_label: String,
    pub picture_spoken: String,
    pub address_label: String,
    pub address: String,
    pub copy_label: String,
    pub copied_label: String,
    pub not_copied_label: String,
    pub own_server: Option<String>,
    pub warnings: Vec<String>,
    pub test: Option<ShownButton>,
    pub tested: Option<ShownReceiverTest>,
    pub only_now: String,
    pub close_label: String,
}

impl ShownReceiversCard {
    pub(crate) fn of(view: &View) -> Option<Self> {
        let shown = ShownReceivers::of(view.session)?;

        let set_up = ShownButton {
            refused: shown.refused,
            ..view.labelled(ShownReceivers::SET_UP, shown.set_up)
        };

        Some(Self {
            title: ShownReceivers::TITLE.to_owned(),
            about: ShownReceivers::ABOUT.to_owned(),
            rows: shown
                .rows
                .into_iter()
                .map(|row| ShownReceiver::of(view, row))
                .collect(),
            nothing: shown.nothing.map(str::to_owned),
            problem: shown.problem,
            try_again_label: ShownReceivers::TRY_AGAIN.to_owned(),
            set_up,
            another_label: ShownReceivers::ANOTHER.to_owned(),
        })
    }
}

impl ShownReceiver {
    fn of(view: &View, row: ReceiverRow) -> Self {
        Self {
            switch: ShownButton {
                refused: row.switch_refused,
                ..view.button(row.switch)
            },
            test: ShownButton {
                refused: row.test_refused,
                ..view.labelled(ReceiverRow::TEST, row.test)
            },
            change_label: ReceiverRow::CHANGE.to_owned(),
            remove: view.labelled(ReceiverRow::REMOVE, row.removal),
            tested: row.tested.map(Into::into),
            id: row.id,
            name: row.name,
            service: row.service.to_owned(),
            leads_to: row.leads_to,
            words: row.words,
            is_on: row.is_on,
        }
    }
}

impl From<ShownTest> for ShownReceiverTest {
    fn from(test: ShownTest) -> Self {
        Self {
            words: test.words,
            is_under_way: test.is_under_way,
            is_trouble: test.is_trouble,
        }
    }
}

impl From<PrinterReceiverText> for ReceiverText {
    fn from(slot: PrinterReceiverText) -> Self {
        match slot {
            PrinterReceiverText::Name => Self::Name,
            PrinterReceiverText::Address => Self::Address,
            PrinterReceiverText::Token => Self::Token,
            PrinterReceiverText::To => Self::To,
            PrinterReceiverText::Shares => Self::Shares,
            PrinterReceiverText::From => Self::From,
            PrinterReceiverText::Until => Self::Until,
            PrinterReceiverText::Opens => Self::Opens,
        }
    }
}

impl From<ReceiverText> for PrinterReceiverText {
    fn from(slot: ReceiverText) -> Self {
        match slot {
            ReceiverText::Name => Self::Name,
            ReceiverText::Address => Self::Address,
            ReceiverText::Token => Self::Token,
            ReceiverText::To => Self::To,
            ReceiverText::Shares => Self::Shares,
            ReceiverText::From => Self::From,
            ReceiverText::Until => Self::Until,
            ReceiverText::Opens => Self::Opens,
        }
    }
}

impl ShownReceiverField {
    fn of(form: &ReceiverForm, slot: ReceiverText) -> Self {
        let field = form.field(slot);

        Self {
            slot: slot.into(),
            label: field.label.to_owned(),
            example: field.example,
            is_secret: field.is_secret,
            help: field.help.map(str::to_owned),
            problem: form.problem(slot),
        }
    }
}

impl ShownReceiverForm {
    pub(crate) fn of(
        form: &ReceiverForm,
        refused: Option<String>,
        is_waiting: bool,
        is_kept: bool,
    ) -> Self {
        let texts = form.shown_texts();
        let field = |slot| ShownReceiverField::of(form, slot);

        Self {
            title: form.title(),
            service_label: ReceiverForm::SERVICE.to_owned(),
            services: form
                .services()
                .map(|names| names.into_iter().map(str::to_owned).collect()),
            service: index(form.service()),
            fields: texts
                .iter()
                .copied()
                .filter(|slot| {
                    !matches!(
                        slot,
                        ReceiverText::Shares
                            | ReceiverText::From
                            | ReceiverText::Until
                            | ReceiverText::Opens
                    )
                })
                .map(field)
                .collect(),
            events_label: ReceiverForm::EVENTS.to_owned(),
            events: form
                .events()
                .into_iter()
                .map(|(label, is_on)| ShownReceiverEvent {
                    label: label.to_owned(),
                    is_on,
                })
                .collect(),
            shares: texts
                .contains(&ReceiverText::Shares)
                .then(|| field(ReceiverText::Shares)),
            quiet_label: ReceiverForm::QUIET.to_owned(),
            is_quiet: form.is_quiet(),
            quiet_fields: texts
                .iter()
                .copied()
                .filter(|slot| matches!(slot, ReceiverText::From | ReceiverText::Until))
                .map(field)
                .collect(),
            quiet_help: form.is_quiet().then(|| ReceiverForm::QUIET_HELP.to_owned()),
            picture_label: ReceiverForm::PICTURE.to_owned(),
            pictures: ReceiverForm::pictures().map(str::to_owned).into(),
            picture: index(form.picture()),
            picture_help: ReceiverForm::PICTURE_HELP.to_owned(),
            opens: field(ReceiverText::Opens),
            save_label: form.save_words().to_owned(),
            back_label: ReceiverForm::BACK.to_owned(),
            refused,
            is_waiting,
            is_kept,
        }
    }
}

impl ShownReceiverCode {
    pub(crate) fn of(view: &View) -> Option<Self> {
        let code = view.session.receivers().code()?;
        let row = ReceiverRow::all(view.session)
            .into_iter()
            .find(|row| row.id == code.id)
            .map(|row| ShownReceiver::of(view, row));

        Some(Self {
            title: ReceiverCode::TITLE.to_owned(),
            install: ReceiverCode::INSTALL.to_owned(),
            phone_label: Phone::CHOICE.to_owned(),
            android: ShownCodePhone::of(code, Phone::Android),
            iphone: ShownCodePhone::of(code, Phone::Iphone),
            open_label: ReceiverCode::OPEN.to_owned(),
            picture_spoken: ReceiverCode::PICTURE.to_owned(),
            address_label: ReceiverCode::ADDRESS.to_owned(),
            address: code.address().to_owned(),
            copy_label: ReceiverCode::COPY.to_owned(),
            copied_label: ReceiverCode::COPIED.to_owned(),
            not_copied_label: ReceiverCode::NOT_COPIED.to_owned(),
            own_server: code.own_server(),
            warnings: code.warnings.clone(),
            tested: row.as_ref().and_then(|row| row.tested.clone()),
            test: row.map(|row| row.test),
            only_now: ReceiverCode::ONLY_NOW.to_owned(),
            close_label: ReceiverCode::CLOSE.to_owned(),
        })
    }
}

impl ShownCodePhone {
    fn of(code: &ReceiverCode, phone: Phone) -> Self {
        Self {
            name: phone.name().to_owned(),
            words: phone.words().to_owned(),
            opens: code.opens_on(phone).to_owned(),
            picture: code.qr(phone).map(Into::into),
        }
    }
}

impl From<&QrCode> for ShownQrCode {
    fn from(code: &QrCode) -> Self {
        let side = code.side();
        let mut dark = vec![false; side as usize * side as usize];

        for (across, down) in code.dark() {
            dark[down as usize * side as usize + across as usize] = true;
        }

        Self { side, dark }
    }
}

impl Debug for ShownQrCode {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("ShownQrCode")
    }
}

impl Debug for ShownCodePhone {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ShownCodePhone")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl Debug for ShownReceiverCode {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ShownReceiverCode")
            .finish_non_exhaustive()
    }
}

fn index(position: usize) -> u32 {
    u32::try_from(position).unwrap_or(u32::MAX)
}
