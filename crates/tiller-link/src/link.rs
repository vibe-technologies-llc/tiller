use std::{
    future::pending,
    sync::Arc,
    thread::{self, JoinHandle},
};

use parking_lot::Mutex;
use tiller_client::{
    Action, CarriedLightsDraft, CloudflarePass, Credential, Depth, Editor, EditorWork, FilePath,
    FilmProbe, LightsEdit, LightsSubject, Likeness, PriceChange, Question, Reach, Session,
    SessionError, Switcher, Ticket,
};
use tiller_protocol::{
    Call,
    calls::{macros::SetupStep, printer::Acknowledged},
};
use tokio::{runtime::Builder, select};

use crate::{
    LinkError, LinkOptions, Standing, Updates, Vouching, roads::Roads, run::keep_connected,
    shared::Shared, surroundings::mind_the_surroundings, trust::Trust,
};

const THREAD_NAME: &str = "tiller-link";

pub struct Link {
    shared: Arc<Shared>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

struct Ending(Arc<Shared>);

impl Drop for Ending {
    fn drop(&mut self) {
        self.0.ended(Standing::Closed);
        self.0.end_the_news();
    }
}

impl Link {
    pub fn start(options: LinkOptions) -> Result<(Self, Updates), LinkError> {
        let is_at_home = options.away.as_ref() != Some(&options.address);
        let vouching = if is_at_home {
            Vouching::at_home(options.address.clone(), options.authorities)
        } else {
            Vouching::default()
        };
        let trust = Trust::vouched(&vouching)?;
        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(LinkError::RuntimeNotStarted)?;
        let (shared, woken) = Shared::new(
            Session::new(options.session),
            options.pass,
            options.likeness,
        );
        let shared = Arc::new(shared);

        let look_around = options.timing.look_around;
        let roads = Roads::new(
            Arc::clone(&shared),
            options.address,
            options.away,
            trust,
            options.timing,
        );
        let roll = options.roll;
        let kept = Ending(Arc::clone(&shared));

        let thread = thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || {
                runtime.block_on(async {
                    let surroundings = async {
                        if roads.are_two() {
                            mind_the_surroundings(&kept.0, look_around).await;
                        } else {
                            pending::<()>().await;
                        }
                    };

                    select! {
                        () = keep_connected(&kept.0, &roads, roll) => {}
                        () = surroundings => {}
                    }
                });
                runtime.shutdown_background();
            })
            .map_err(LinkError::ThreadNotStarted)?;

        let updates = Updates::new(Arc::clone(&shared), woken);
        let link = Self {
            shared,
            thread: Mutex::new(Some(thread)),
        };

        Ok((link, updates))
    }

    pub fn read<T>(&self, look: impl FnOnce(&Session) -> T) -> T {
        self.shared.read(look)
    }

    pub fn read_with_standing<T>(&self, look: impl FnOnce(&Session, &Standing) -> T) -> T {
        self.shared.read_with_standing(look)
    }

    pub fn standing(&self) -> Standing {
        self.shared.standing()
    }

    pub fn emergency_stop(&self) -> Result<Ticket<Acknowledged>, SessionError> {
        self.shared.change(|session, _| session.emergency_stop())
    }

    pub fn press(
        &self,
        action: &Action,
        agreed_to: Option<&Question>,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        self.shared
            .change(|session, now| session.press(now, action, agreed_to))
    }

    pub fn send_typed(&self, text: &str) -> Result<Ticket<Acknowledged>, SessionError> {
        self.shared
            .change(|session, now| session.send_typed(now, text))
    }

    pub fn call<C: Call>(&self, call: &C) -> Result<Ticket<C::Reply>, SessionError>
    where
        C::Reply: Send + Sync + 'static,
    {
        self.shared.change(|session, _| session.call(call))
    }

    pub fn sign_in(&self, credential: Credential) {
        self.shared
            .change(|session, now| session.sign_in(now, credential));
    }

    pub fn sign_in_at(&self, credential: Credential, source: Option<String>) {
        self.shared
            .change(|session, now| session.sign_in_at(now, credential, source));
    }

    pub fn sign_out(&self) -> Result<(), SessionError> {
        self.shared.change(Session::sign_out)
    }

    pub fn read_everything(&self) {
        self.shared.change(|session, _| session.read_everything());
    }

    pub fn read_the_overview_only(&self) {
        self.shared
            .change(|session, _| session.read_the_overview_only());
    }

    pub fn read_prints(&self, reach: Reach) {
        self.shared.change(|session, _| session.read_prints(reach));
    }

    pub fn read_prints_again(&self) {
        self.shared.change(|session, _| session.read_prints_again());
    }

    pub fn look_up_print(&self, id: &str) {
        self.shared.change(|session, _| session.look_up_print(id));
    }

    pub fn read_files(&self, folder: &FilePath, depth: Depth) {
        self.shared
            .change(|session, _| session.read_files(folder, depth));
    }

    pub fn look_into_folder(&self, folder: &FilePath, depth: Depth) {
        self.shared
            .change(|session, _| session.look_into_folder(folder, depth));
    }

    pub fn read_files_again(&self) {
        self.shared.change(|session, _| session.read_files_again());
    }

    pub fn go_on_editing(&self, editor: &mut Editor) -> EditorWork {
        self.shared
            .change(|session, now| editor.go_on(session, now))
    }

    pub fn read_check(&self, file: &FilePath) {
        self.shared.change(|session, _| session.read_check(file));
    }

    pub fn read_queue(&self) {
        self.shared.change(|session, _| session.read_queue());
    }

    pub fn read_queue_again(&self) {
        self.shared.change(|session, _| session.read_queue_again());
    }

    pub fn look_at_the_queue_again(&self) {
        self.shared
            .change(|session, _| session.look_at_the_queue_again());
    }

    pub fn read_setup(&self) {
        self.shared.change(|session, _| session.read_setup());
    }

    pub fn read_setup_again(&self) {
        self.shared.change(|session, _| session.read_setup_again());
    }

    pub fn look_at_the_setup_again(&self) {
        self.shared
            .change(|session, _| session.look_at_the_setup_again());
    }

    pub fn tick_a_step(&self, step: &SetupStep, is_on: bool) {
        self.shared
            .change(|session, _| session.tick_a_step(step, is_on));
    }

    pub fn put_the_setup_aside(&self) -> Result<Ticket<Acknowledged>, SessionError> {
        self.shared
            .change(|session, _| session.put_the_setup_aside())
    }

    pub fn read_computer(&self) {
        self.shared.change(|session, _| session.read_computer());
    }

    pub fn read_computer_again(&self) {
        self.shared
            .change(|session, _| session.read_computer_again());
    }

    pub fn look_at_the_computer_again(&self) {
        self.shared
            .change(|session, _| session.look_at_the_computer_again());
    }

    pub fn look_for_devices_again(&self) {
        self.shared
            .change(|session, _| session.look_for_devices_again());
    }

    pub fn read_cameras(&self) {
        self.shared.change(|session, _| session.read_cameras());
    }

    pub fn read_for_the_switcher(&self) {
        self.shared
            .change(|session, _| Switcher::ask_for_what_it_lists(session));
    }

    pub fn read_cameras_again(&self) {
        self.shared
            .change(|session, _| session.read_cameras_again());
    }

    pub fn look_at_the_cameras_again(&self) {
        self.shared
            .change(|session, _| session.look_at_the_cameras_again());
    }

    pub fn read_spools(&self) {
        self.shared.change(|session, _| session.read_spools());
    }

    pub fn read_spools_again(&self) {
        self.shared.change(|session, _| session.read_spools_again());
    }

    pub fn look_at_the_spools_again(&self) {
        self.shared
            .change(|session, _| session.look_at_the_spools_again());
    }

    pub fn open_the_spool_list(&self) {
        self.shared
            .change(|session, _| session.open_the_spool_list());
    }

    pub fn close_the_spool_list(&self) {
        self.shared
            .change(|session, _| session.close_the_spool_list());
    }

    pub fn take_up_the_lights_draft(&self, draft: CarriedLightsDraft) {
        self.shared
            .change(|session, _| session.take_up_the_lights_draft(draft));
    }

    pub fn read_lights(&self) {
        self.shared.change(|session, _| session.read_lights());
    }

    pub fn read_lights_again(&self) {
        self.shared.change(|session, _| session.read_lights_again());
    }

    pub fn look_at_the_lights_again(&self) {
        self.shared
            .change(|session, _| session.look_at_the_lights_again());
    }

    pub fn open_the_lights(&self, subject: &LightsSubject) {
        self.shared
            .change(|session, _| session.open_the_lights(subject));
    }

    pub fn edit_the_lights(&self, edit: LightsEdit) {
        self.shared
            .change(|session, _| session.edit_the_lights(edit));
    }

    pub fn close_the_lights(&self) {
        self.shared.change(|session, _| session.close_the_lights());
    }

    pub fn leave_the_lights(&self) {
        self.shared.change(|session, _| session.leave_the_lights());
    }

    pub fn set_up_a_camera(&self, uid: &str) {
        self.shared
            .change(|session, _| session.set_up_a_camera(uid));
    }

    pub fn leave_the_camera_settings(&self) {
        self.shared
            .change(|session, _| session.leave_the_camera_settings());
    }

    pub fn try_the_encoders_again(&self) {
        self.shared
            .change(|session, _| session.try_the_encoders_again());
    }

    pub fn read_timelapse(&self) {
        self.shared.change(|session, _| session.read_timelapse());
    }

    pub fn read_timelapse_again(&self) {
        self.shared
            .change(|session, _| session.read_timelapse_again());
    }

    pub fn look_at_the_timelapse_again(&self) {
        self.shared
            .change(|session, _| session.look_at_the_timelapse_again());
    }

    pub fn read_updates(&self) {
        self.shared.change(|session, _| session.read_updates());
    }

    pub fn read_updates_again(&self) {
        self.shared
            .change(|session, _| session.read_updates_again());
    }

    pub fn look_at_the_updates_again(&self) {
        self.shared
            .change(|session, _| session.look_at_the_updates_again());
    }

    pub fn film_was_measured(&self, probe: FilmProbe) {
        self.shared
            .change(|session, _| session.film_was_measured(probe));
    }

    pub fn read_receivers(&self) {
        self.shared.change(|session, _| session.read_receivers());
    }

    pub fn read_receivers_again(&self) {
        self.shared
            .change(|session, _| session.read_receivers_again());
    }

    pub fn forget_the_code(&self) {
        self.shared.change(|session, _| session.forget_the_code());
    }

    pub fn read_settings(&self) {
        self.shared.change(|session, _| session.read_settings());
    }

    pub fn look_for_presets_elsewhere(&self) {
        self.shared
            .change(|session, _| session.look_for_presets_elsewhere());
    }

    pub fn read_prices(&self) {
        self.shared.change(|session, _| session.read_prices());
    }

    pub fn change_prices(
        &self,
        change: &PriceChange,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        self.shared
            .change(|session, _| session.change_prices(change))
    }

    pub fn pass(&self) -> Option<CloudflarePass> {
        self.shared.pass()
    }

    pub fn take_pass(&self, pass: Option<CloudflarePass>) {
        self.shared.take_pass(pass);
    }

    pub fn likeness(&self) -> Option<Likeness> {
        self.shared.likeness()
    }

    pub fn take_likeness(&self, likeness: Likeness) {
        self.shared.take_likeness(likeness);
    }

    pub fn check_now(&self) {
        self.shared.doubt();
    }

    pub fn network_changed(&self) {
        self.shared.doubt();
    }

    pub fn close(&self) {
        self.shared.close();
    }

    pub fn close_and_wait(&self) {
        self.close();

        if let Some(thread) = self.thread.lock().take() {
            let _a_panic_has_been_printed = thread.join();
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.close();
    }
}
