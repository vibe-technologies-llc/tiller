mod api_key;
mod bell;
mod camera_desk;
mod clock;
mod core;
mod desk;
mod pages;
mod painter;
mod preset_desk;
mod receiver_desk;
mod run;
mod sending;
mod teller;
mod theme_desk;
mod user_desk;
mod view;
mod viewer_hand;
mod viewer_load;
mod wishes;

use std::sync::Arc;

use tiller_client::{Likeness, Question, SessionOptions};
use tiller_link::{Address, Authorities};
use tiller_protocol::calls::server::ClientKind;

use self::core::Core;
pub use self::{
    api_key::PrinterApiKey, camera_desk::PrinterCameraForm, painter::PictureWish,
    preset_desk::PrinterPresetForm, receiver_desk::PrinterReceiverForm,
    theme_desk::PrinterThemeForm, user_desk::PrinterUsersForm, view::View, viewer_load::ViewerLoad,
};
use crate::{
    MobileError, Pressed, PrinterAction, PrinterCredential, PrinterListener, ShownConsole,
    ShownMacro, ShownMovement, ShownNotice, ShownOffer, ShownOutputs, ShownPrint, ShownQuestion,
    ShownStanding, ShownTemperatures,
};

const CLIENT_NAME: &str = "tiller";

#[derive(uniffi::Object)]
pub struct PrinterConnection {
    core: Arc<Core>,
}

impl Drop for PrinterConnection {
    fn drop(&mut self) {
        self.core.leave();
    }
}

#[uniffi::export]
impl PrinterConnection {
    #[uniffi::constructor]
    pub fn new(
        name: String,
        address: String,
        credential: Option<Arc<PrinterCredential>>,
        likeness: Option<String>,
        listener: Box<dyn PrinterListener>,
    ) -> Result<Arc<Self>, MobileError> {
        let address: Address = address.parse().map_err(|_| MobileError::NotAnAddress)?;
        let name = match name.trim() {
            "" => address.host().to_owned(),
            name => name.to_owned(),
        };
        let likeness = likeness
            .map(|kept| {
                Likeness::from_what_was_kept(&kept).ok_or(MobileError::LikenessNotUnderstood)
            })
            .transpose()?;
        let options = SessionOptions {
            learns_the_ways: true,
            reads_the_settings: true,
            credential: credential.map(|credential| credential.0.clone()),
            ..SessionOptions::new(CLIENT_NAME, env!("CARGO_PKG_VERSION"), ClientKind::Mobile)
        };

        let core = Arc::new(Core::new(name, address, likeness, options));

        teller::start(Arc::clone(&core), listener)?;

        Ok(Arc::new(Self { core }))
    }

    pub fn name(&self) -> String {
        self.core.name.clone()
    }

    pub fn address(&self) -> String {
        self.core.address.to_string()
    }

    pub fn likeness(&self) -> Option<String> {
        self.core.likeness()?.to_be_kept()
    }

    pub fn it_is_the_same_printer(&self) {
        self.core.it_is_the_same_printer();
    }

    pub fn trust_the_authorities(&self, pem: Option<String>) -> Result<(), MobileError> {
        let authorities = pem
            .as_deref()
            .map(|text| Authorities::read(text.as_bytes(), clock::since_the_epoch()))
            .transpose()
            .map_err(MobileError::UnfitAuthority)?;

        self.core
            .trust_the_authorities(authorities.unwrap_or_default());
        Ok(())
    }

    pub fn trust_the_kept_authorities(&self, pem: String) -> Result<(), MobileError> {
        let authorities = Authorities::kept(&pem).map_err(MobileError::UnfitAuthority)?;

        self.core.trust_the_authorities(authorities);
        Ok(())
    }

    pub fn connect(&self) -> Result<(), MobileError> {
        self.core.connect()
    }

    pub fn disconnect(&self) {
        self.core.disconnect();
    }

    pub fn check_now(&self) {
        self.core.check_now();
    }

    pub fn emergency_stop(&self) -> Pressed {
        self.core.emergency_stop()
    }

    pub fn offer(&self, action: PrinterAction) -> Result<ShownOffer, MobileError> {
        let action = self.core.look(|view| action.into_action(view.session))?;

        Ok(ShownOffer::of(action.label(), &self.core.offer(&action)))
    }

    pub fn press(
        &self,
        action: PrinterAction,
        agreed_to: Option<ShownQuestion>,
    ) -> Result<Pressed, MobileError> {
        self.core
            .press(action, agreed_to.map(Question::from).as_ref())
    }

    pub fn send_typed(&self, text: String) -> Pressed {
        self.core.send_typed(&text)
    }

    pub fn standing(&self) -> ShownStanding {
        self.core.look(ShownStanding::of)
    }

    pub fn print(&self) -> Option<ShownPrint> {
        self.core.look(ShownPrint::of)
    }

    pub fn temperatures(&self) -> ShownTemperatures {
        self.core.look(ShownTemperatures::of)
    }

    pub fn movement(&self) -> ShownMovement {
        self.core.look(ShownMovement::of)
    }

    pub fn outputs(&self) -> ShownOutputs {
        self.core.look(ShownOutputs::of)
    }

    pub fn macros(&self) -> Vec<ShownMacro> {
        self.core.look(ShownMacro::all)
    }

    pub fn console(&self, newest: u32) -> ShownConsole {
        self.core.look(|view| ShownConsole::of(view, newest))
    }

    pub fn notices(&self) -> Vec<ShownNotice> {
        self.core.notices()
    }

    pub fn dismiss(&self, notice: u32) {
        self.core.dismiss(notice);
    }
}
