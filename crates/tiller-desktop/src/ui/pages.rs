mod arrivals;
mod bed_mesh;
mod calendar;
mod cameras;
mod console;
mod dashboard;
mod editor;
mod files;
mod history;
mod lights;
mod machine;
mod overview;
mod queue;
mod sections;
mod settings;
mod setup;
mod timelapse;
mod viewer;

use std::time::Duration;

use gpui::{
    AnyView, App, Context, Div, DragMoveEvent, Entity, ExternalPaths, FontWeight, IntoElement,
    MouseButton, MouseMoveEvent, Pixels, PlatformInput, Point, Render, Role, ScrollHandle,
    SharedString, Task, Window, div, prelude::*, px,
};
use tiller_client::{Destination, Editor, FilePath, Page, SetupHead, Tone};

#[cfg(test)]
pub use self::cameras::{LivePicture, Tile};
#[cfg(test)]
pub use self::dashboard::Draws;
#[cfg(not(test))]
use self::editor::EditorPage;
#[cfg(test)]
pub use self::editor::EditorPage;
#[cfg(test)]
pub use self::files::FileList;
#[cfg(test)]
pub use self::history::PrintList;
#[cfg(not(test))]
use self::machine::Machine;
#[cfg(test)]
pub use self::machine::{CardsDrawn, Machine};
#[cfg(test)]
pub use self::queue::QueueList;
#[cfg(not(test))]
use self::settings::Settings;
#[cfg(test)]
pub use self::settings::{Settings, SettingsDrawn};
#[cfg(test)]
pub use self::setup::Setup;
#[cfg(not(test))]
use self::setup::Setup;
pub use self::{
    bed_mesh::{BedMap, BedMesh, BedSurface, ByHandBar, by_hand_sample},
    cameras::{Cameras, Knobs, OneCamera, face_of, offer_line},
    console::Console,
    dashboard::{
        Dashboard, arranged_card, filament_line, part_line, sensor_line, spool_face, spool_row,
    },
    editor::{Paper, Room as EditorRoom, no_text, saving_line},
    files::{
        Dragged, Files, Sending, check_shown, columns_that_fit, file_line, picture_of, press,
        transfer_line,
    },
    history::{History, print_line},
    lights::{Lights, LightsKnobs, StripDrawing},
    machine::{curves, endstop_list, note_line, power_line, run_shown, service_line, update_line},
    queue::{Queue, Room, queue_line},
    settings::{
        check_line, offered_line, own_test_line, preset_line, receiver_line, theme_line,
        theme_sample,
    },
    timelapse::{Timelapse, film_card, head_face},
    viewer::{OpenFile, ViewerPage, Viewing, nothing_open},
};
use self::{
    console::ConsoleDesk,
    files::{FilesDesk, judge},
};
use crate::{
    assistant::Assistant,
    desk::{Desk, Sought},
    ui::{
        banner::Banner,
        controls::Controls,
        in_hand::{self, Held, Target},
        navigation::Shown,
        parts::{empty::Empty, scroll::Scrollbar, sight::ScrollsToTheFocus, viewport::Viewport},
        skin::Skin,
    },
};

const WIDEST: f32 = 1360.0;
const LOWEST_EDITOR: f32 = 380.0;
const BETWEEN_PULLS: Duration = Duration::from_millis(16);

enum Built {
    Overview(Entity<overview::Overview>),
    Dashboard(Entity<Dashboard>),
    Files(Entity<Files>),
    Queue(Entity<Queue>),
    History(Entity<History>),
    Console(Entity<Console>),
    Machine(Entity<Machine>),
    Setup(Entity<Setup>),
    Settings(Entity<Settings>),
    BedMesh(Entity<BedMesh>),
    Timelapse(Entity<Timelapse>),
    Lights(Entity<Lights>),
    Cameras(Entity<Cameras>),
    Camera(Entity<OneCamera>),
    Viewer(Entity<ViewerPage>),
    Editor(Entity<EditorPage>),
}

pub struct PageArea {
    banner: Option<Entity<Banner>>,
    by_hand_bar: Option<Entity<ByHandBar>>,
    parts: Option<AnyView>,
    controls: Option<Controls>,
    page: Option<Built>,
    console_desk: ConsoleDesk,
    files_desk: Option<FilesDesk>,
    desk: Entity<Desk>,
    assistant: Entity<Assistant>,
    scroll: ScrollHandle,
    shown: Shown,
    held_at: Option<Point<Pixels>>,
    pulling: Option<Task<()>>,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl Built {
    fn view(&self) -> AnyView {
        match self {
            Self::Overview(overview) => overview.clone().into(),
            Self::Dashboard(dashboard) => dashboard.clone().into(),
            Self::Files(files) => files.clone().into(),
            Self::Queue(queue) => queue.clone().into(),
            Self::History(history) => history.clone().into(),
            Self::Console(console) => console.clone().into(),
            Self::Machine(machine) => machine.clone().into(),
            Self::Setup(setup) => setup.clone().into(),
            Self::Settings(settings) => settings.clone().into(),
            Self::BedMesh(bed_mesh) => bed_mesh.clone().into(),
            Self::Lights(lights) => lights.clone().into(),
            Self::Timelapse(timelapse) => timelapse.clone().into(),
            Self::Cameras(cameras) => cameras.clone().into(),
            Self::Camera(camera) => camera.clone().into(),
            Self::Viewer(viewer) => viewer.clone().into(),
            Self::Editor(editor) => editor.clone().into(),
        }
    }
}

impl PageArea {
    pub fn new(
        desk: &Entity<Desk>,
        assistant: &Entity<Assistant>,
        banner: Option<Entity<Banner>>,
        parts: Option<AnyView>,
        controls: Option<Controls>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_in(desk, window, |area, desk, window, cx| {
            let shown = shown_at(desk.read(cx));

            if area.shown != shown {
                area.shown = shown;
                area.parts = None;
                area.scroll = ScrollHandle::new();
                area.build(window, cx);
                cx.notify();
            }

            area.show_what_is_sought(window, cx);
        })
        .detach();

        let mut area = Self {
            shown: shown_at(desk.read(cx)),
            banner,
            by_hand_bar: controls
                .as_ref()
                .map(|controls| cx.new(|cx| ByHandBar::new(controls, desk, cx))),
            parts,
            files_desk: controls
                .as_ref()
                .map(|controls| FilesDesk::new(controls, desk, window, cx)),
            controls,
            page: None,
            console_desk: ConsoleDesk::default(),
            desk: desk.clone(),
            assistant: assistant.clone(),
            scroll: ScrollHandle::new(),
            held_at: None,
            pulling: None,
            #[cfg(test)]
            times_drawn: 0,
        };

        area.build(window, cx);
        area
    }

    fn build(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.page = match (self.shown, &self.controls) {
            (Shown::Overview, Some(controls)) => Some(Built::Overview(
                cx.new(|cx| overview::Overview::new(&self.desk, controls, cx)),
            )),

            (Shown::Page(Page::Dashboard), Some(controls)) => {
                self.files_desk.as_ref().map(|files_desk| {
                    let (viewer, scroll) = (files_desk.viewer(), self.scroll.clone());

                    Built::Dashboard(
                        cx.new(|cx| {
                            Dashboard::new(controls, &self.desk, viewer, scroll, window, cx)
                        }),
                    )
                })
            }

            (Shown::Page(Page::Files), Some(controls)) => {
                self.files_desk.as_ref().map(|files_desk| {
                    let scroll = self.scroll.clone();

                    Built::Files(
                        cx.new(|cx| {
                            Files::new(controls, &self.desk, files_desk, scroll, window, cx)
                        }),
                    )
                })
            }

            (Shown::Page(Page::Queue), Some(controls)) => {
                Some(Built::Queue(cx.new(|cx| {
                    Queue::new(controls, &self.desk, self.scroll.clone(), window, cx)
                })))
            }

            (Shown::Page(Page::History), Some(controls)) => {
                self.files_desk.as_ref().map(|files_desk| {
                    let (viewer, scroll) = (files_desk.viewer().clone(), self.scroll.clone());

                    Built::History(
                        cx.new(|cx| History::new(controls.clone(), viewer, scroll, window, cx)),
                    )
                })
            }

            (Shown::Page(Page::Console), Some(controls)) => {
                let desk = self.console_desk.clone();

                Some(Built::Console(
                    cx.new(|cx| Console::new(controls, desk, window, cx)),
                ))
            }

            (Shown::Page(Page::Machine), Some(controls)) => {
                let desk = &self.desk;

                self.files_desk.as_ref().map(|files_desk| {
                    Built::Machine(cx.new(|cx| Machine::new(controls, desk, files_desk, cx)))
                })
            }

            (Shown::Setup, Some(controls)) => {
                Some(Built::Setup(cx.new(|cx| {
                    Setup::new(controls, &self.desk, self.scroll.clone(), window, cx)
                })))
            }

            (Shown::Page(Page::Settings), controls) => {
                Some(Built::Settings(cx.new(|cx| {
                    Settings::new(&self.desk, &self.assistant, controls.as_ref(), cx)
                })))
            }

            (Shown::Page(Page::BedMesh), Some(controls)) => Some(Built::BedMesh(
                cx.new(|cx| BedMesh::new(controls, window, cx)),
            )),

            (Shown::Page(Page::Timelapse), Some(controls)) => {
                self.files_desk.as_ref().map(|files_desk| {
                    Built::Timelapse(
                        cx.new(|cx| Timelapse::new(controls, &self.desk, files_desk, window, cx)),
                    )
                })
            }

            (Shown::Page(Page::Lights), Some(controls)) => Some(Built::Lights(
                cx.new(|cx| Lights::new(controls, self.scroll.clone(), cx)),
            )),

            (Shown::Page(Page::Cameras), Some(controls)) => Some(Built::Cameras(
                cx.new(|cx| Cameras::new(controls, &self.desk, window, cx)),
            )),

            (Shown::Camera, Some(controls)) => {
                let uid = self.desk.read(cx).camera_set_up().map(str::to_owned);

                uid.map(|uid| {
                    let scroll = self.scroll.clone();

                    Built::Camera(
                        cx.new(|cx| OneCamera::new(controls, &self.desk, &uid, scroll, window, cx)),
                    )
                })
            }

            (Shown::Page(Page::Viewer), Some(_)) => self.files_desk.as_ref().map(|files_desk| {
                Built::Viewer(cx.new(|cx| ViewerPage::new(files_desk.viewer(), cx)))
            }),

            (Shown::Editor, Some(controls)) => {
                let editing = self.desk.read(cx).editing().cloned();

                editing
                    .zip(self.files_desk.as_ref())
                    .map(|(editing, files_desk)| {
                        let desk = &self.desk;

                        Built::Editor(cx.new(|cx| {
                            EditorPage::new(&editing, desk, files_desk, controls, window, cx)
                        }))
                    })
            }

            _ => None,
        };
    }

    fn show_what_is_sought(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let sought = self.desk.update(cx, |desk, _| desk.take_what_is_sought());

        match (sought, &self.page) {
            (Some(Sought::File(path)), Some(Built::Files(files))) => {
                files.update(cx, |files, cx| files.show_the_file(path, window, cx));
            }

            (Some(Sought::Toolpaths(path)), _) => {
                if let Some(files_desk) = &self.files_desk {
                    let viewing = files_desk.viewer().viewing().clone();

                    viewing.update(cx, |viewing, cx| viewing.show(path, cx));
                }
            }

            _ => {}
        }
    }

    pub fn place(&self, cx: &App) -> Option<Destination> {
        match (self.shown, &self.page) {
            (Shown::Overview, _) => Some(Destination::AllPrinters),
            (Shown::Setup, _) => Some(Destination::KlipperSetup),
            (Shown::Camera, _) => self
                .desk
                .read(cx)
                .camera_set_up()
                .map(|uid| Destination::Camera(uid.to_owned())),
            (Shown::Page(_), Some(Built::Files(files))) => Some(
                files
                    .read(cx)
                    .shown_file(cx)
                    .map_or(Destination::Page(Page::Files), Destination::File),
            ),
            (Shown::Page(page), _) => Some(Destination::Page(page)),
            (Shown::Editor | Shown::Parts, _) => None,
        }
    }

    pub fn show_the_list_of_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Built::Files(files)) = &self.page {
            files.update(cx, |files, cx| files.back_to_the_list(window, cx));
        }
    }

    fn takes_arrivals_into(&self, cx: &App) -> Option<FilePath> {
        let open = self.files_desk.as_ref()?.open_folder(cx);

        match self.shown {
            Shown::Page(Page::Files) => Some(open),
            Shown::Page(_) if open.is_among_gcodes() => Some(open),
            Shown::Page(_) => Some(FilePath::gcodes()),
            _ => None,
        }
    }

    fn pull_along(&mut self, held_at: Point<Pixels>, window: &Window, cx: &mut Context<Self>) {
        let is_begun = self.held_at.is_none();

        self.held_at = Some(held_at);

        if !is_begun {
            return;
        }

        self.pulling = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(BETWEEN_PULLS).await;

                let goes_on = this.update_in(cx, |area, window, cx| {
                    if !cx.has_active_drag() {
                        area.held_at = None;
                        cx.notify();
                        return false;
                    }

                    let viewport = Viewport::new(area.scroll.clone());
                    let is_over_the_page =
                        area.held_at.filter(|at| area.scroll.bounds().contains(at));

                    if let Some(at) = is_over_the_page
                        && viewport.pull(at.y)
                    {
                        cx.notify();
                        aim_again_once_drawn(at, window);
                    }

                    true
                });

                if !goes_on.unwrap_or(false) {
                    return;
                }
            }
        }));
    }

    #[cfg(test)]
    pub fn scroll(&self) -> &ScrollHandle {
        &self.scroll
    }

    #[cfg(test)]
    pub fn editor(&self) -> Option<&Entity<EditorPage>> {
        match &self.page {
            Some(Built::Editor(editor)) => Some(editor),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn viewer(&self) -> Option<&Entity<ViewerPage>> {
        match &self.page {
            Some(Built::Viewer(viewer)) => Some(viewer),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn bed_mesh(&self) -> Option<&Entity<BedMesh>> {
        match &self.page {
            Some(Built::BedMesh(bed_mesh)) => Some(bed_mesh),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn console(&self) -> Option<&Entity<Console>> {
        match &self.page {
            Some(Built::Console(console)) => Some(console),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn dashboard(&self) -> Option<&Entity<Dashboard>> {
        match &self.page {
            Some(Built::Dashboard(dashboard)) => Some(dashboard),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn files(&self) -> Option<&Entity<Files>> {
        match &self.page {
            Some(Built::Files(files)) => Some(files),
            _ => None,
        }
    }

    pub fn sending(&self) -> Option<Entity<Sending>> {
        self.files_desk.as_ref().map(FilesDesk::sending).cloned()
    }

    #[cfg(test)]
    pub fn files_desk(&self) -> Option<&FilesDesk> {
        self.files_desk.as_ref()
    }

    #[cfg(test)]
    pub fn machine(&self) -> Option<&Entity<Machine>> {
        match &self.page {
            Some(Built::Machine(machine)) => Some(machine),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn queue(&self) -> Option<&Entity<Queue>> {
        match &self.page {
            Some(Built::Queue(queue)) => Some(queue),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn settings(&self) -> Option<&Entity<Settings>> {
        match &self.page {
            Some(Built::Settings(settings)) => Some(settings),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn setup(&self) -> Option<&Entity<Setup>> {
        match &self.page {
            Some(Built::Setup(setup)) => Some(setup),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn lights(&self) -> Option<&Entity<Lights>> {
        match &self.page {
            Some(Built::Lights(lights)) => Some(lights),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn timelapse(&self) -> Option<&Entity<Timelapse>> {
        match &self.page {
            Some(Built::Timelapse(timelapse)) => Some(timelapse),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn shown(&self) -> Shown {
        self.shown
    }

    #[cfg(test)]
    pub fn cameras(&self) -> Option<&Entity<Cameras>> {
        match &self.page {
            Some(Built::Cameras(cameras)) => Some(cameras),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn camera(&self) -> Option<&Entity<OneCamera>> {
        match &self.page {
            Some(Built::Camera(camera)) => Some(camera),
            _ => None,
        }
    }

    fn title(&self) -> &'static str {
        match self.shown {
            Shown::Overview => tiller_client::OverviewRow::TITLE,
            Shown::Page(page) => page.title(),
            Shown::Camera => Page::Cameras.title(),
            Shown::Setup => SetupHead::TITLE,
            Shown::Editor => Editor::NAME,
            Shown::Parts => "Parts",
        }
    }

    fn aiming_at(&self, folder: FilePath) -> Option<gpui::AnyElement> {
        let judges = judge(&self.controls.as_ref()?.connection, folder);

        Some(
            in_hand::takes_aim(
                Target::Page,
                move |held, cx| judges(held, cx).filter(|_| matches!(held, Held::Arrivals(_))),
                None,
            )
            .into_any_element(),
        )
    }

    #[cfg(test)]
    pub fn history(&self) -> Option<&Entity<History>> {
        match &self.page {
            Some(Built::History(history)) => Some(history),
            _ => None,
        }
    }
}

impl Render for PageArea {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let words = self.title();
        let empty = match (self.shown, &self.page) {
            (Shown::Page(page), None) => Some(Empty::new(
                page.into(),
                Page::NOT_BUILT_YET,
                page.will_hold(),
            )),

            _ => None,
        };

        let arrivals = self.takes_arrivals_into(cx);
        let inviting = arrivals
            .as_ref()
            .zip(self.controls.as_ref())
            .and_then(|(folder, controls)| arrivals::inviting(&controls.connection, folder, cx));
        let aiming = arrivals.clone().and_then(|folder| self.aiming_at(folder));
        let sending = self.files_desk.as_ref().map(|desk| {
            div()
                .absolute()
                .left(px(24.0))
                .bottom(px(12.0))
                .child(desk.sending().clone())
        });
        let dropped_on = arrivals.zip(self.files_desk.as_ref().map(FilesDesk::sending).cloned());

        let is_editor = matches!(self.page, Some(Built::Editor(_)));
        let inside = div()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .when(!is_editor, |inside| inside.max_w(px(WIDEST)))
            .px(px(24.0))
            .pt(px(8.0))
            .pb(px(24.0))
            .when(self.shown != Shown::Overview, |inside| {
                inside.children(self.banner.clone())
            })
            .when(
                !matches!(
                    self.shown,
                    Shown::Overview | Shown::Page(Page::BedMesh) | Shown::Parts
                ),
                |inside| inside.children(self.by_hand_bar.clone()),
            )
            .map(|inside| match self.page {
                Some(Built::Console(_)) => inside.min_h_full(),
                Some(Built::Editor(_)) => inside.h_full().min_h(px(LOWEST_EDITOR)),

                Some(
                    Built::Dashboard(_)
                    | Built::Files(_)
                    | Built::Queue(_)
                    | Built::Setup(_)
                    | Built::Lights(_)
                    | Built::Camera(_),
                ) => inside,

                _ => inside.child(title(words).pb(px(20.0))),
            })
            .children(self.page.as_ref().map(Built::view))
            .children(empty)
            .children(self.parts.clone());

        div()
            .relative()
            .size_full()
            .on_drag_move(
                cx.listener(|area, event: &DragMoveEvent<Dragged>, window, cx| {
                    area.pull_along(event.event.position, window, cx);
                }),
            )
            .on_drag_move(
                cx.listener(|area, event: &DragMoveEvent<ExternalPaths>, window, cx| {
                    area.pull_along(event.event.position, window, cx);
                }),
            )
            .when_some(dropped_on, |page, (folder, sending)| {
                page.on_drop(move |arrivals: &ExternalPaths, _, cx| {
                    let (folder, paths) = (folder.clone(), arrivals.paths().to_vec());

                    sending.update(cx, |_, cx| Sending::take_dropped(folder, paths, None, cx));
                })
            })
            .children(aiming)
            .child(ScrollsToTheFocus::new(
                &self.scroll,
                div()
                    .id("page")
                    .debug_selector(|| "page-area".to_owned())
                    .role(Role::Main)
                    .aria_label(words)
                    .track_scroll(&self.scroll)
                    .size_full()
                    .overflow_y_scroll()
                    .child(inside),
            ))
            .children(sending)
            .children(inviting)
            .child(Scrollbar::new("page-scrollbar", &self.scroll))
    }
}

fn aim_again_once_drawn(at: Point<Pixels>, window: &Window) {
    window.on_next_frame(move |window, cx| {
        let nudge = MouseMoveEvent {
            position: at,
            pressed_button: Some(MouseButton::Left),
            modifiers: window.modifiers(),
        };

        window.dispatch_event(PlatformInput::MouseMove(nudge), cx);
    });
}

fn shown_at(desk: &Desk) -> Shown {
    if desk.editing().is_some() {
        Shown::Editor
    } else if desk.overview() {
        Shown::Overview
    } else if desk.shows_parts() {
        Shown::Parts
    } else if desk.is_setting_klipper_up() {
        Shown::Setup
    } else if desk.camera_set_up().is_some() {
        Shown::Camera
    } else {
        Shown::Page(desk.page())
    }
}

fn state_line(words: impl Into<SharedString>, tone: Tone, skin: Skin) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .text_color(skin.muted)
        .child(
            div()
                .flex_none()
                .size(px(8.0))
                .rounded_full()
                .bg(skin.tone(tone)),
        )
        .child(div().min_w_0().child(words.into()))
}

fn title(words: impl IntoElement) -> Div {
    div()
        .text_size(px(32.0))
        .line_height(px(42.0))
        .font_weight(FontWeight::BOLD)
        .child(words)
}
