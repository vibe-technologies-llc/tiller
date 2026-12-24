use std::time::Duration;

use tiller_client::{
    Action, Axis, CameraSetup, Chart, CheckRow, CommandLine, FileDeed, FilePath, JobCard, Lamp,
    LightsDeed, LightsDesk, MachineDeed, MacroForm, MacroList, OfferedCamera, Onlooker, Output,
    OwnTestRow, Plot, PresetRow, PrintRow, QueueDeed, QuickLights, Readiness, Session, SetupRow,
    SetupWork, ShownAxis, ShownCamera, ShownDashboard, ShownJob, ShownLights, ShownOutput,
    ShownTemperature, Thermal, TimelapseDeed, Tint, UpdateDeed, UpdateRow, Vocabulary,
};

#[derive(Debug, Default)]
pub struct Views {
    pub actions: Vec<Action>,
    pub drawn_names: Vec<String>,
}

pub fn views_of(session: &Session, typed: f64) -> Views {
    let mut views = Views::default();

    views.the_printer(session, typed);
    views.the_files_and_prints(session);
    views.the_computer_and_updates(session);
    views.the_settings_and_cameras(session, typed);
    views.the_lights(session);

    views
}

impl Views {
    fn the_printer(&mut self, session: &Session, typed: f64) {
        let _ = session.summary();
        let _ = JobCard::of(session, |_| 0);
        let _ = ShownJob::of(session);
        let _ = ShownDashboard::of(session);
        let _ = Readiness::to_move(session);
        let _ = Readiness::to_extrude(session);
        let _ = Chart::of(
            session,
            Plot {
                width: 640.0,
                height: 320.0,
                span: Chart::SPAN,
            },
        );
        let _ = Vocabulary::of(session);
        let _ = session.console().entries().count();
        let _ = CommandLine::default();

        for axis in Axis::ALL {
            let _ = ShownAxis::of(session, axis);
        }

        for thermal in Thermal::all(session) {
            let _ = ShownTemperature::of(session, &thermal.object);

            self.actions.push(thermal.set_to(typed));
        }

        for output in Output::all(session) {
            let _ = ShownOutput::of(session, &output.object);

            self.actions.push(output.set_to(typed));
        }

        for lamp in Lamp::all(session) {
            self.actions.push(lamp.switched(session, typed > 0.0));
            self.actions.push(lamp.dimmed_to(session, None, typed));
            self.actions
                .push(lamp.tinted(session, Some(0), Tint::ALL[0]));
        }

        for known in MacroList::all(session) {
            self.actions.push(MacroForm::of(&known).run());
        }

        for object in session.known().printer.printed_objects() {
            self.actions.push(Action::ExcludeObject {
                name: object.name.clone(),
            });
        }
    }

    fn the_files_and_prints(&mut self, session: &Session) {
        let gcodes = FilePath::gcodes();
        let named = session
            .queue()
            .jobs()
            .iter()
            .map(|job| (job.job_id.clone(), job.filename.clone()))
            .collect::<Vec<_>>();

        for (id, filename) in named {
            for offered in QueueDeed::with_one(session, &id) {
                self.actions
                    .extend(offered.deed.action(session.queue(), &id));
            }

            self.actions.push(Action::Start { file: filename });
        }

        for past in session.prints().prints() {
            let _ = PrintRow::of(session, past, 32, Duration::ZERO, |_| 0);

            self.actions.push(past.deletion());
        }

        for name in ["cube.gcode", "vault", "a b.gcode", ".thumbs"] {
            let Some(path) = gcodes.join(name) else {
                continue;
            };
            let paths = [path.clone()];

            for offered in FileDeed::with_one(session, &path) {
                self.actions.extend(offered.deed.action(session, &paths));
            }

            self.actions
                .extend(FileDeed::Delete.action(session, &paths));
            self.actions.push(Action::Start {
                file: path.in_its_root().to_owned(),
            });
        }
    }

    fn the_computer_and_updates(&mut self, session: &Session) {
        self.actions.extend(MachineDeed::over_the_computer(session));

        let services = tiller_client::ServiceRow::all(session).unwrap_or_default();

        self.actions.extend(
            services
                .into_iter()
                .flat_map(|service| service.deeds)
                .map(MachineDeed::action),
        );

        for device in tiller_client::PowerRow::all(session).unwrap_or_default() {
            self.actions.push(
                MachineDeed::SwitchDevice {
                    name: device.name,
                    is_on: device.is_on != Some(true),
                }
                .action(),
            );
        }

        for row in UpdateRow::all(session, |_| 0) {
            self.drawn_names.push(row.title);
            self.drawn_names.push(row.versions);
            self.drawn_names.extend(row.words);

            for deed in [
                UpdateDeed::Forward {
                    name: row.name.clone(),
                },
                UpdateDeed::Back {
                    name: row.name.clone(),
                },
                UpdateDeed::Recover {
                    name: row.name,
                    is_hard: true,
                },
            ] {
                self.actions.push(deed.into());
            }
        }

        let _ = SetupRow::all(session);

        self.actions.push(SetupWork::as_shown(session));
        self.actions.push(UpdateDeed::Look.into());
        self.actions.push(UpdateDeed::Everything.into());
        self.actions.push(Action::Timelapse(TimelapseDeed::Render));
        self.actions
            .push(Action::Timelapse(TimelapseDeed::SavePictures));
    }

    fn the_lights(&mut self, session: &Session) {
        let _ = QuickLights::of(session);

        if let Some(desk) = LightsDesk::of(session) {
            self.drawn_names.push(desk.title.clone());
            self.actions.push(desk.preview());
            self.actions.push(LightsDeed::Keep.into());

            for picture in desk
                .pictures
                .into_iter()
                .filter_map(|titled| titled.picture)
            {
                let _ = picture.laid_out(360.0);
            }
        }

        let Some(shown) = ShownLights::of(session) else {
            return;
        };

        for scene in shown.scenes {
            self.drawn_names.push(scene.name);
            self.actions.push(scene.apply);
            self.actions.push(scene.delete);
        }

        for strip in shown.strips {
            self.drawn_names.push(strip.name.clone());
            self.drawn_names.extend(strip.troubles.clone());
            self.actions.push(strip.turned(!strip.is_used));
            self.actions.push(strip.tinted(1, Tint::ALL[0]));
            self.actions.push(strip.darkened(0));
            self.actions.extend(strip.follow);
            self.actions.extend(strip.forget);
        }
    }

    fn the_settings_and_cameras(&mut self, session: &Session, typed: f64) {
        for row in PresetRow::all(session) {
            self.drawn_names.push(row.name);
            self.actions.push(row.press);
            self.actions.push(row.deletion);
        }

        self.actions
            .extend(CheckRow::all(session).into_iter().map(|row| row.press));
        self.actions
            .extend(OwnTestRow::all(session).into_iter().map(|row| row.deletion));
        self.actions.extend(
            OfferedCamera::all(session)
                .into_iter()
                .map(|offered| offered.action),
        );

        let onlooker = Onlooker {
            host: "printer.local".to_owned(),
            plays_video: true,
            ..Onlooker::default()
        };

        for camera in ShownCamera::all(session, &onlooker) {
            self.drawn_names.push(camera.name);
        }

        let Some(setup) = CameraSetup::of(session) else {
            return;
        };

        self.actions.push(setup.switch.clone());
        self.actions.push(setup.remove.clone());

        for setting in setup
            .first
            .iter()
            .chain(setup.folds.iter().flat_map(|fold| &fold.settings))
        {
            self.actions.extend(setting.choosing(0));
            self.actions.extend(setting.turned(typed > 0.0));
            self.actions.extend(setting.at(typed));
        }
    }
}
