mod api_key;
mod bell;
mod camera_desk;
mod camera_watch;
mod carrying;
mod clock;
mod cloudflare;
mod command_desk;
mod core;
mod desk;
mod pages;
mod painter;
mod preset_desk;
mod price_desk;
mod print_import;
mod receiver_desk;
mod run;
mod sending;
mod stir;
mod teller;
mod test_desk;
mod theme_desk;
mod transfers;
mod user_desk;
mod view;
mod viewer_hand;
mod viewer_load;
mod wishes;

use std::sync::Arc;

use tiller_client::{
    Action, LARGEST_PICTURE, LONGEST_SIDE, Likeness, OverviewRow, Page, Question, Session,
    SessionOptions,
};
use tiller_link::{Address, Authorities};
use tiller_protocol::calls::server::ClientKind;

use self::core::Core;
pub use self::{
    api_key::PrinterApiKey, camera_desk::PrinterCameraForm, camera_watch::PrinterCameraWatch,
    cloudflare::PrinterCloudflareSignIn, command_desk::PrinterCommandLine, painter::PictureWish,
    preset_desk::PrinterPresetForm, price_desk::PrinterPriceForm, print_import::PrinterPrintImport,
    receiver_desk::PrinterReceiverForm, test_desk::PrinterOwnTestForm,
    theme_desk::PrinterThemeForm, transfers::PrinterTransfers, user_desk::PrinterUsersForm,
    view::View, viewer_load::ViewerLoad,
};
use crate::{
    MobileError, Pressed, PrinterAction, PrinterConsoleFilter, PrinterCredential, PrinterHeader,
    PrinterListener, PrinterMacroField, PrinterPass, ShownAddress, ShownChosenStride, ShownConsole,
    ShownDashboard, ShownJobCard, ShownMacro, ShownMacroRun, ShownMovement, ShownNotice,
    ShownOffer, ShownOutputs, ShownPrint, ShownQuestion, ShownStanding, ShownTemperatures,
    StrideKind,
};

const CLIENT_NAME: &str = "tiller";

#[uniffi::export]
pub fn read_address(text: String) -> Result<String, MobileError> {
    text.parse()
        .map(|address: Address| address.to_string())
        .map_err(|_| MobileError::NotAnAddress)
}

#[uniffi::export]
pub fn read_away_address(text: String) -> Result<String, MobileError> {
    let typed = text.trim();
    let whole = if typed.contains("://") {
        typed.to_owned()
    } else {
        format!("https://{typed}")
    };
    let address: Address = whole.parse().map_err(|_| MobileError::NotAnAddress)?;

    if !address.is_protected_on_the_way() {
        return Err(MobileError::UnprotectedAway);
    }

    Ok(if address.is_secure() {
        address.to_string()
    } else {
        format!("http://{address}")
    })
}

#[uniffi::export]
pub fn name_of(typed: String, address: String) -> Result<String, MobileError> {
    let address: Address = address.parse().map_err(|_| MobileError::NotAnAddress)?;

    Ok(named(&typed, &address))
}

#[uniffi::export]
pub fn check_authority(pem: String) -> Result<(), MobileError> {
    read_authorities(&pem).map(drop)
}

fn offered_pages(session: &Session) -> Vec<Page> {
    Page::ALL
        .into_iter()
        .filter(|page| page.is_offered(session))
        .collect()
}

fn named(typed: &str, address: &Address) -> String {
    match typed.trim() {
        "" => address.host().to_owned(),
        name => name.to_owned(),
    }
}

fn read_authorities(pem: &str) -> Result<Authorities, MobileError> {
    Authorities::read(pem.as_bytes(), clock::since_the_epoch()).map_err(MobileError::UnfitAuthority)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct PictureLimits {
    pub bytes: u32,
    pub longest_side: u32,
}

#[uniffi::export]
pub fn picture_limits() -> PictureLimits {
    PictureLimits {
        bytes: u32::try_from(LARGEST_PICTURE).unwrap_or(u32::MAX),
        longest_side: LONGEST_SIDE,
    }
}

#[uniffi::export]
pub fn stop_of(printer: String) -> String {
    OverviewRow::stop(&printer)
}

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
        away: Option<String>,
        credential: Option<Arc<PrinterCredential>>,
        pass: Option<Arc<PrinterPass>>,
        likeness: Option<String>,
        listener: Box<dyn PrinterListener>,
    ) -> Result<Arc<Self>, MobileError> {
        let address: Address = address.parse().map_err(|_| MobileError::NotAnAddress)?;
        let away = away
            .map(|text| {
                text.parse::<Address>()
                    .map_err(|_| MobileError::NotAnAddress)
            })
            .transpose()?;
        let name = named(&name, &address);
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

        let core = Arc::new(Core::new(
            name,
            address,
            away,
            pass.map(|pass| pass.0.clone()),
            likeness,
            options,
        ));

        teller::start(Arc::clone(&core), listener)?;

        Ok(Arc::new(Self { core }))
    }

    pub fn name(&self) -> String {
        self.core.name.clone()
    }

    pub fn address(&self) -> String {
        self.core.address.to_string()
    }

    pub fn away_address(&self) -> Option<String> {
        self.core.away.as_ref().map(ToString::to_string)
    }

    pub fn url_of(&self, place: ShownAddress) -> String {
        if place.is_at_the_printer {
            self.core.is_answering_at().0.url_of(&place.address)
        } else {
            place.address
        }
    }

    pub fn headers_for_url(&self, url: String) -> Vec<PrinterHeader> {
        self.core.headers_for_url(&url)
    }

    pub fn url_for_picture(&self, place: ShownAddress) -> Option<String> {
        if place.is_at_the_printer {
            self.url_to_carry(self.url_of(place))
        } else {
            Some(place.address)
        }
    }

    pub fn url_to_carry(&self, address: String) -> Option<String> {
        let holds_a_credential = self.core.credential().is_some()
            || self
                .core
                .run()
                .is_some_and(|run| run.link.read(Session::needs_a_token));

        if holds_a_credential {
            self.core.with_a_fresh_token(&address)
        } else {
            let run = self.core.run()?;

            run.link
                .read(|session| (!session.wants_a_key()).then_some(address))
        }
    }

    pub fn likeness(&self) -> Option<String> {
        self.core.likeness()?.to_be_kept()
    }

    pub fn it_is_the_same_printer(&self) {
        self.core.it_is_the_same_printer();
    }

    pub fn trust_the_authorities(&self, pem: Option<String>) -> Result<(), MobileError> {
        let authorities = pem.as_deref().map(read_authorities).transpose()?;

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

    pub fn network_changed(&self) {
        self.core.network_changed();
    }

    pub fn take_pass(&self, pass: Option<Arc<PrinterPass>>) {
        self.core.take_pass(pass.map(|pass| pass.0.clone()));
    }

    pub fn pass_to_be_kept(&self) -> Option<String> {
        self.core.pass()?.to_be_kept()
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

    pub fn job(&self) -> ShownJobCard {
        self.core.look(ShownJobCard::of)
    }

    pub fn dashboard(&self) -> ShownDashboard {
        self.core.look(ShownDashboard::of)
    }

    pub fn temperatures(&self) -> ShownTemperatures {
        self.core.look(ShownTemperatures::of)
    }

    pub fn movement(&self) -> ShownMovement {
        self.core.look(ShownMovement::of)
    }

    pub fn chosen_stride(&self, kind: StrideKind, text: String) -> ShownChosenStride {
        self.core
            .look(|view| ShownChosenStride::of(view, kind, text))
    }

    pub fn outputs(&self) -> ShownOutputs {
        self.core.look(ShownOutputs::of)
    }

    pub fn macros(&self) -> Vec<ShownMacro> {
        self.core.look(ShownMacro::all)
    }

    pub fn run_of_macro(
        &self,
        name: String,
        fields: Vec<PrinterMacroField>,
    ) -> Option<ShownMacroRun> {
        self.core
            .look(|view| ShownMacroRun::of(view, &name, &fields))
    }

    pub fn console(&self, newest: u32) -> ShownConsole {
        self.core.look(|view| ShownConsole::of(view, newest))
    }

    pub fn turn_console_filter(&self, filter: PrinterConsoleFilter, is_on: bool) {
        self.core.turn_console_filter(filter.into(), is_on);
    }

    pub fn notices(&self) -> Vec<ShownNotice> {
        self.core.notices()
    }

    pub fn dismiss(&self, notice: u32) {
        self.core.dismiss(notice);
    }
}

impl PrinterConnection {
    pub(crate) fn press_made_here(&self, action: Action) -> Pressed {
        self.core.press_made_here(action).0
    }

    pub(crate) fn shown_with<T>(&self, look: impl FnOnce(&Session) -> T) -> T {
        self.core.look(|view| look(view.session))
    }
}
