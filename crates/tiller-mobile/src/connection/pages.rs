use std::sync::Arc;

use tiller_client::{
    Day, Depth, FileSearch, Lamp, Look, NetworkCameraForm, PresetForm, PresetRow, PriceForm,
    ReceiverForm, ReceiverRow, Session, ShownThemes, SigningWay, Span, SpoolPicker, ThemeForm,
    ThemeRow, Unfilled,
};
use tiller_link::Link;

use super::{
    PrinterConnection,
    api_key::PrinterApiKey,
    camera_desk::PrinterCameraForm,
    command_desk::PrinterCommandLine,
    offered_pages,
    preset_desk::PrinterPresetForm,
    price_desk::PrinterPriceForm,
    print_import::PrinterPrintImport,
    receiver_desk::PrinterReceiverForm,
    test_desk::PrinterOwnTestForm,
    theme_desk::PrinterThemeForm,
    user_desk::PrinterUsersForm,
    viewer_load::ViewerLoad,
    wishes::{
        FolderWish, look_up_the_print, read_the_history, read_the_machine, read_the_settings,
        read_the_statistics, read_the_timelapse,
    },
};
use crate::{
    MobileError, Pressed, PrinterAction, PrinterArea, PrinterDownloadWay, PrinterLightsEdit,
    PrinterLightsSubject, PrinterSpan, PrinterTypedLight, PrinterUserForm, ShownArranging,
    ShownByHand, ShownCameraSettings, ShownCameras, ShownChannel, ShownChosen, ShownCurves,
    ShownFiles, ShownFolderChoice, ShownHistory, ShownLights, ShownMachine, ShownMesh,
    ShownMeshReading, ShownPage, ShownPrintDetails, ShownQueue, ShownReceiverCode,
    ShownReceiversCard, ShownSettings, ShownSignIn, ShownSpoolCard, ShownSpoolChoices,
    ShownStatistics, ShownTimelapse, ShownTrace, ShownUsers, ShownViewerPage, ZoneChange,
    action::file_path, shown::plot, zone::Zone,
};

#[uniffi::export]
impl PrinterConnection {
    pub fn keep_time_of(&self, changes: Vec<ZoneChange>) -> Result<(), MobileError> {
        self.core.keep_the_time_of(Zone::of(changes)?);
        Ok(())
    }

    pub fn sign_in(
        &self,
        name: String,
        password: String,
        source: Option<String>,
    ) -> Result<(), MobileError> {
        let credential = SigningWay::User
            .credential("", &name, &password)
            .map_err(|missing| match missing {
                Unfilled::Password => MobileError::PasswordMissing,
                Unfilled::Username | Unfilled::ApiKey => MobileError::UsernameMissing,
            })?;

        self.core.sign_in(credential, source);
        Ok(())
    }

    pub fn sign_in_with_api_key(&self, key: String) -> Result<(), MobileError> {
        let credential = SigningWay::ApiKey
            .credential(&key, "", "")
            .map_err(|_| MobileError::ApiKeyMissing)?;

        self.core.sign_in(credential, None);
        Ok(())
    }

    pub fn sign_out(&self) -> Pressed {
        self.core.sign_out()
    }

    pub fn signing_in(&self) -> ShownSignIn {
        let is_protected = self.core.is_answering_at().0.is_protected_on_the_way();

        self.core.look(|view| ShownSignIn::of(view, is_protected))
    }

    pub fn credential_to_be_kept(&self) -> Option<String> {
        self.core.credential()?.to_be_kept()
    }

    pub fn open_folder(&self, folder: String) -> Result<(), MobileError> {
        let folder = file_path(&folder)?;
        let search = FileSearch::default();
        let depth = search.depth();

        let wished = FolderWish {
            folder: folder.clone(),
            search,
        };

        self.core.wish(
            PrinterArea::Files,
            |wishes| wishes.files = Some(wished),
            |link| link.read_files(&folder, depth),
        );
        Ok(())
    }

    pub fn search_files(&self, text: String) {
        let Some(mut wish) = self.core.wishes().files else {
            return;
        };

        wish.search.text = text;

        let (folder, depth) = (wish.folder.clone(), wish.search.depth());

        self.core.wish(
            PrinterArea::Files,
            |wishes| wishes.files = Some(wish),
            |link| link.read_files(&folder, depth),
        );
    }

    pub fn read_files_again(&self) {
        self.core
            .wish(PrinterArea::Files, |_| {}, Link::read_files_again);
    }

    pub fn files(&self, first: u32, count: u32) -> Option<ShownFiles> {
        self.core.look(|view| ShownFiles::of(view, first, count))
    }

    pub fn look_into_folder(&self, folder: String, is_all_below: bool) -> Result<(), MobileError> {
        let folder = file_path(&folder)?;
        let depth = if is_all_below {
            Depth::Below
        } else {
            Depth::Here
        };

        self.core.look_into_folder(&folder, depth);
        Ok(())
    }

    pub fn chosen_files(&self, items: Vec<String>) -> ShownChosen {
        self.core.look(|view| ShownChosen::of(view, &items))
    }

    pub fn download_way(&self, items: Vec<String>) -> Option<PrinterDownloadWay> {
        self.core.look(|view| PrinterDownloadWay::of(view, &items))
    }

    pub fn folder_choice(
        &self,
        folder: String,
        items: Vec<String>,
    ) -> Result<ShownFolderChoice, MobileError> {
        let folder = file_path(&folder)?;

        Ok(self
            .core
            .look(|view| ShownFolderChoice::of(view, &folder, &items)))
    }

    pub fn read_queue(&self) {
        self.core.wish(PrinterArea::Queue, |_| {}, Link::read_queue);
    }

    pub fn read_queue_again(&self) {
        self.core
            .wish(PrinterArea::Queue, |_| {}, Link::read_queue_again);
    }

    pub fn queue(&self, first: u32, count: u32) -> ShownQueue {
        self.core.look(|view| ShownQueue::of(view, first, count))
    }

    pub fn read_history(&self, newest: u32) {
        let newest = usize::try_from(newest).unwrap_or(usize::MAX);

        self.core.wish(
            PrinterArea::History,
            |wishes| wishes.history = Some(wishes.history.unwrap_or_default().max(newest)),
            |link| read_the_history(link, newest),
        );
    }

    pub fn read_history_again(&self) {
        self.core
            .wish(PrinterArea::History, |_| {}, Link::read_prints_again);
    }

    pub fn history(&self, first: u32, count: u32) -> ShownHistory {
        self.core.look(|view| ShownHistory::of(view, first, count))
    }

    pub fn new_print_import(&self) -> Arc<PrinterPrintImport> {
        PrinterPrintImport::new(Arc::clone(&self.core))
    }

    pub fn read_statistics(&self, span: PrinterSpan) {
        let now = super::clock::since_the_epoch();
        let reach = self
            .core
            .look(|view| Span::from(span).reach(Day::of(now, view.seconds_east())));

        self.core.wish(
            PrinterArea::History,
            |wishes| wishes.statistics = Some(reach),
            |link| read_the_statistics(link, reach),
        );
    }

    pub fn statistics(
        &self,
        span: PrinterSpan,
        width: f64,
        height: f64,
    ) -> Result<ShownStatistics, MobileError> {
        if !(width.is_finite() && height.is_finite()) {
            return Err(MobileError::NotANumber);
        }

        Ok(self
            .core
            .look(|view| ShownStatistics::of(view, span.into(), width, height)))
    }

    pub fn open_print(&self, id: String) {
        let asked = id.clone();

        self.core.wish(
            PrinterArea::History,
            |wishes| wishes.print = Some(asked),
            |link| look_up_the_print(link, &id),
        );
    }

    pub fn print_details(&self) -> Option<ShownPrintDetails> {
        self.core.look(ShownPrintDetails::of)
    }

    pub fn close_print(&self) {
        self.core
            .wish(PrinterArea::History, |wishes| wishes.print = None, |_| {});
    }

    pub fn open_camera_settings(&self, uid: String) {
        let onlooker = self.core.onlooker();
        let asked = uid.clone();

        self.core.wish(
            PrinterArea::Cameras,
            |wishes| {
                wishes.cameras = Some(onlooker);
                wishes.camera_setup = Some(asked);
            },
            |link| link.set_up_a_camera(&uid),
        );
    }

    pub fn camera_settings(&self) -> Option<ShownCameraSettings> {
        self.core.look(ShownCameraSettings::of)
    }

    pub fn close_camera_settings(&self) {
        self.core.wish(
            PrinterArea::Cameras,
            |wishes| wishes.camera_setup = None,
            Link::leave_the_camera_settings,
        );
    }

    pub fn try_the_encoders_again(&self) {
        self.core
            .wish(PrinterArea::Cameras, |_| {}, Link::try_the_encoders_again);
    }

    pub fn new_preset(&self) -> Arc<PrinterPresetForm> {
        let form = self.core.look(|view| PresetForm::new(view.session));

        PrinterPresetForm::new(Arc::clone(&self.core), form)
    }

    pub fn change_preset(&self, id: String) -> Option<Arc<PrinterPresetForm>> {
        let form = self.core.look(|view| {
            let row = PresetRow::all(view.session)
                .into_iter()
                .find(|row| row.id == id)?;

            Some(PresetForm::of(view.session, &row.id, &row.preset))
        })?;

        Some(PrinterPresetForm::new(Arc::clone(&self.core), form))
    }

    pub fn copy_theme(&self, id: String) -> Option<Arc<PrinterThemeForm>> {
        let form = self.core.look(|view| {
            theme_row(view.session, &id).map(|row| ThemeForm::like(view.session, &row))
        })?;

        Some(PrinterThemeForm::new(Arc::clone(&self.core), form))
    }

    pub fn change_theme(&self, id: String) -> Option<Arc<PrinterThemeForm>> {
        let form = self.core.look(|view| {
            theme_row(view.session, &id)
                .filter(ThemeRow::is_kept)
                .map(|row| ThemeForm::of(&row))
        })?;

        Some(PrinterThemeForm::new(Arc::clone(&self.core), form))
    }

    pub fn read_users(&self) {
        self.core.wish(PrinterArea::Users, |_| {}, |_| {});
        self.core.read_users();
    }

    pub fn users(&self) -> Option<ShownUsers> {
        let is_protected = self.core.is_answering_at().0.is_protected_on_the_way();

        self.core.look(|view| ShownUsers::of(view, is_protected))
    }

    pub fn new_user_form(&self, form: PrinterUserForm) -> Arc<PrinterUsersForm> {
        PrinterUsersForm::new(Arc::clone(&self.core), form)
    }

    pub fn api_key(&self) -> Arc<PrinterApiKey> {
        PrinterApiKey::new(Arc::clone(&self.core))
    }

    pub fn read_bed_mesh(&self) {
        self.core.wish(PrinterArea::BedMesh, |_| {}, |_| {});
    }

    pub fn bed_mesh(&self, first_row: u32, rows: u32) -> ShownMesh {
        self.core.look(|view| ShownMesh::of(view, first_row, rows))
    }

    pub fn bed_mesh_reading(&self, row: u32, column: u32) -> Option<ShownMeshReading> {
        self.core
            .look(|view| ShownMeshReading::of(view.session, row, column))
    }

    pub fn by_hand(&self) -> Option<ShownByHand> {
        self.core.look(ShownByHand::of)
    }

    pub fn view_file(&self, file: Option<String>) -> Result<(), MobileError> {
        let path = file.as_deref().map(file_path).transpose()?;
        let mut desk = self.core.viewer.lock();

        let is_another = desk.viewer.named() != path.as_ref();

        if is_another {
            desk.load += 1;
        }

        desk.viewer.name(path);
        desk.turns += 1;

        let is_open = desk.viewer.is_open_as_named();

        drop(desk);

        if is_another {
            self.core.painter.end_the_thread();
        }

        if is_open {
            self.core.stir_the_painter_if_it_can();
        }

        self.core.wish(PrinterArea::Viewer, |_| {}, |_| {});
        Ok(())
    }

    pub fn load_viewed_file(&self) -> Option<Arc<ViewerLoad>> {
        let now = super::clock::since_the_epoch();

        let (turn, path) = self.core.look(|view| {
            let mut desk = self.core.viewer.lock();

            let path = desk.viewer.named().cloned()?;

            desk.load += 1;
            desk.viewer.load(view.session, &path, now);
            desk.turns += 1;

            Some((desk.load, path))
        })?;

        self.core.stir_the_painter_if_it_can();
        self.core.bell.nudge();

        Some(ViewerLoad::new(
            Arc::clone(&self.core),
            turn,
            path.served_at(),
        ))
    }

    pub fn viewer(&self) -> ShownViewerPage {
        self.core
            .look(|view| ShownViewerPage::of(view, &self.core.viewer.lock().viewer))
    }

    pub fn read_cameras(&self) {
        let onlooker = self.core.onlooker();

        self.core.wish(
            PrinterArea::Cameras,
            |wishes| wishes.cameras = Some(onlooker),
            Link::read_cameras,
        );
    }

    pub fn read_cameras_again(&self) {
        self.core
            .wish(PrinterArea::Cameras, |_| {}, Link::read_cameras_again);
    }

    pub fn cameras(&self) -> ShownCameras {
        self.core.look(ShownCameras::of)
    }

    pub fn new_network_camera(&self) -> Arc<PrinterCameraForm> {
        let form = self.core.look(|view| NetworkCameraForm::new(view.session));

        PrinterCameraForm::new(Arc::clone(&self.core), form)
    }

    pub fn read_timelapse(&self, films: u32) {
        let films = usize::try_from(films).unwrap_or(usize::MAX);

        self.core.wish(
            PrinterArea::Timelapse,
            |wishes| wishes.films = Some(films),
            read_the_timelapse,
        );
    }

    pub fn timelapse(&self) -> ShownTimelapse {
        self.core.look(ShownTimelapse::of)
    }

    pub fn read_lights(&self) {
        self.core
            .wish(PrinterArea::Lights, |_| {}, Link::read_lights);
    }

    pub fn read_lights_again(&self) {
        self.core
            .wish(PrinterArea::Lights, |_| {}, Link::read_lights_again);
    }

    pub fn lights(&self, width: f64) -> ShownLights {
        self.core.look(|view| ShownLights::of(view, width))
    }

    pub fn light_typed(
        &self,
        strip: String,
        target: u32,
        text: String,
    ) -> Option<PrinterTypedLight> {
        self.core
            .look(|view| PrinterTypedLight::of(view.session, &strip, target, &text))
    }

    pub fn open_lights(&self, subject: PrinterLightsSubject) {
        if let Some(run) = self.core.run() {
            run.link.open_the_lights(&subject.into());
        }

        self.core.bell.nudge();
    }

    pub fn edit_lights(&self, edit: PrinterLightsEdit) -> Result<(), MobileError> {
        if !edit.is_finite() {
            return Err(MobileError::NotANumber);
        }

        let edit = self.core.look(|view| edit.into_edit(view.session));

        if let Some((run, edit)) = self.core.run().zip(edit) {
            run.link.edit_the_lights(edit);
        }

        self.core.bell.nudge();
        Ok(())
    }

    pub fn close_lights(&self) {
        if let Some(run) = self.core.run() {
            run.link.close_the_lights();
        }

        self.core.bell.nudge();
    }

    pub fn leave_lights(&self) {
        if let Some(run) = self.core.run() {
            run.link.leave_the_lights();
        }

        self.core.bell.nudge();
    }

    pub fn pages(&self) -> Vec<ShownPage> {
        self.core.look(|view| {
            offered_pages(view.session)
                .into_iter()
                .map(ShownPage::of)
                .collect()
        })
    }

    pub fn read_machine(&self) {
        self.core
            .wish(PrinterArea::Machine, |_| {}, read_the_machine);
    }

    pub fn read_machine_again(&self) {
        self.core
            .wish(PrinterArea::Machine, |_| {}, Link::read_computer_again);
    }

    pub fn read_updates_again(&self) {
        self.core
            .wish(PrinterArea::Machine, |_| {}, Link::read_updates_again);
    }

    pub fn machine(&self) -> ShownMachine {
        self.core.look(ShownMachine::of)
    }

    pub fn read_settings(&self) {
        self.core
            .wish(PrinterArea::Settings, |_| {}, read_the_settings);
    }

    pub fn settings(&self) -> ShownSettings {
        self.core.look(ShownSettings::of)
    }

    pub fn arranging(&self) -> ShownArranging {
        self.core.look(ShownArranging::of)
    }

    pub fn new_own_test(&self) -> Arc<PrinterOwnTestForm> {
        PrinterOwnTestForm::new(Arc::clone(&self.core))
    }

    pub fn change_prices(&self) -> Option<Arc<PrinterPriceForm>> {
        let form = self.core.look(|view| {
            PriceForm::why_not(view.session)
                .is_none()
                .then(|| PriceForm::of(view.session))
        })?;

        Some(PrinterPriceForm::new(Arc::clone(&self.core), form))
    }

    pub fn command_line(&self) -> Arc<PrinterCommandLine> {
        PrinterCommandLine::new(Arc::clone(&self.core))
    }

    pub fn read_spools(&self) {
        self.core
            .wish(PrinterArea::Spools, |_| {}, Link::read_spools);
    }

    pub fn read_spools_again(&self) {
        self.core
            .wish(PrinterArea::Spools, |_| {}, Link::read_spools_again);
    }

    pub fn spool_card(&self) -> Option<ShownSpoolCard> {
        self.core.look(ShownSpoolCard::of)
    }

    pub fn open_the_spool_list(&self) {
        self.core.wish(
            PrinterArea::Spools,
            |wishes| wishes.spool_picker = Some(SpoolPicker::default()),
            Link::open_the_spool_list,
        );
    }

    pub fn search_spools(&self, text: String) {
        self.core.wish(
            PrinterArea::Spools,
            |wishes| {
                if let Some(picker) = &mut wishes.spool_picker {
                    picker.search_for(text);
                }
            },
            |_| {},
        );
    }

    pub fn close_the_spool_list(&self) {
        self.core.wish(
            PrinterArea::Spools,
            |wishes| wishes.spool_picker = None,
            Link::close_the_spool_list,
        );
    }

    pub fn spool_choices(&self) -> Option<ShownSpoolChoices> {
        self.core.look(ShownSpoolChoices::of)
    }

    pub fn read_receivers(&self) {
        self.core
            .wish(PrinterArea::Receivers, |_| {}, Link::read_receivers);
    }

    pub fn read_receivers_again(&self) {
        self.core
            .wish(PrinterArea::Receivers, |_| {}, Link::read_receivers_again);
    }

    pub fn receivers(&self) -> Option<ShownReceiversCard> {
        self.core.look(ShownReceiversCard::of)
    }

    pub fn new_receiver(&self) -> Arc<PrinterReceiverForm> {
        let form = self.core.look(|view| ReceiverForm::new(view.session));

        PrinterReceiverForm::new(Arc::clone(&self.core), None, form)
    }

    pub fn change_receiver(&self, id: String) -> Option<Arc<PrinterReceiverForm>> {
        let form = self.core.look(|view| {
            let row = ReceiverRow::all(view.session)
                .into_iter()
                .find(|row| row.id == id)?;

            Some(ReceiverForm::of(view.session, &row.receiver))
        })?;

        Some(PrinterReceiverForm::new(
            Arc::clone(&self.core),
            Some(id),
            form,
        ))
    }

    pub fn receiver_code(&self) -> Option<ShownReceiverCode> {
        self.core.look(ShownReceiverCode::of)
    }

    pub fn forget_the_code(&self) {
        self.core.forget_the_code();
    }

    pub fn read_temperature_curves(&self) {
        self.core
            .wish(PrinterArea::TemperatureCurves, |_| {}, |_| {});
    }

    pub fn sensor_traces(&self) -> Vec<ShownTrace> {
        self.core.look(ShownTrace::all)
    }

    pub fn light_with(
        &self,
        id: String,
        channel: ShownChannel,
        percent: f64,
    ) -> Result<Option<PrinterAction>, MobileError> {
        if !percent.is_finite() {
            return Err(MobileError::NotANumber);
        }

        Ok(self.core.look(|view| {
            let lamp = Lamp::all(view.session)
                .into_iter()
                .find(|lamp| lamp.object == id)?;

            Some(
                lamp.with(view.session, None, channel.into(), percent)
                    .into(),
            )
        }))
    }

    pub fn temperature_curves(
        &self,
        width: f64,
        height: f64,
        seconds: u32,
    ) -> Result<ShownCurves, MobileError> {
        let plot = plot(width, height, seconds)?;

        Ok(self.core.look(|view| ShownCurves::of(view, plot)))
    }
}

fn theme_row(session: &Session, id: &str) -> Option<ThemeRow> {
    ShownThemes::of(Some(session), &Look::default(), false)
        .rows
        .into_iter()
        .find(|row| row.id == id)
}
