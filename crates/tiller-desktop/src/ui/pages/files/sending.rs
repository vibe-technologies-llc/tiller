use std::{
    collections::HashMap,
    env, fs,
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};

use gpui::{
    AnyElement, AnyWindowHandle, Context, Entity, FocusHandle, IntoElement, PathPromptOptions,
    Render, Role, Subscription, Task, Window, div, prelude::*, px,
};
use tiller_client::{
    Depth, Download, FilePath, Icon, Notice, Question, Reason, Session, ShownTransfer, Topic,
    Upload, UploadId, Uploads, format, with_token,
};
use tiller_link::{Carry, Haul, LinkError, Load};
use tiller_protocol::{Secret, calls::access::GetOneShotToken};

use crate::{
    clock::since_the_epoch,
    connection::{Asked, Heard},
    films::{FilmStore, Shelved, open_with_the_player},
    ui::{
        controls::{Controls, question_body},
        parts::{
            button::{Button, Look},
            progress::Progress,
        },
        skin::Skin,
    },
};

const SILENCE: Duration = Duration::from_secs(30);
const ANSWERS_WITHIN: Duration = Duration::from_mins(5);
const BETWEEN_LOOKS: Duration = Duration::from_millis(250);
const DOWNLOADS: &str = "Downloads";
const TALLEST: f32 = 240.0;
const PANEL: f32 = 460.0;

type Token = Option<Asked<Secret>>;

pub struct Sending {
    controls: Controls,
    window: AnyWindowHandle,
    uploads: Uploads,
    sources: HashMap<UploadId, PathBuf>,
    under_way: Option<(UploadId, Task<()>)>,
    downloads: Vec<Fetching>,
    last_download: usize,
    films: Option<FilmStore>,
    is_asking: bool,
    _following: [Subscription; 2],
}

struct Fetching {
    id: usize,
    download: Download,
    under_way: Option<Task<()>>,
    into: PathBuf,
    is_to_be_watched: bool,
}

struct WouldReplace {
    sending: Entity<Sending>,
    question: Question,
    no: FocusHandle,
    answered: Option<bool>,
}

struct Found {
    path: PathBuf,
    name: String,
    size: u64,
    is_a_folder: bool,
}

impl Sending {
    pub fn new(controls: &Controls, window: &Window, cx: &mut Context<Self>) -> Self {
        let following = [
            cx.subscribe(&controls.connection, |sending, _, Heard(changes), cx| {
                if changes.is_about(Topic::Files) || changes.is_about(Topic::Phase) {
                    sending.go_on(cx);
                }
            }),
            cx.observe(&controls.overlays, |sending, _, cx| sending.ask_soon(cx)),
        ];

        Self {
            controls: controls.clone(),
            window: window.window_handle(),
            uploads: Uploads::default(),
            sources: HashMap::new(),
            under_way: None,
            downloads: Vec::new(),
            last_download: 0,
            films: FilmStore::usual(),
            is_asking: false,
            _following: following,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.uploads.is_empty() && self.downloads.is_empty()
    }

    fn is_busy(&self) -> bool {
        self.uploads.is_busy() || self.downloads.iter().any(|one| !one.download.is_over())
    }

    #[cfg(test)]
    pub fn words_of_each(&self) -> Vec<String> {
        let now = since_the_epoch();
        let uploads = self.uploads.shown(now).into_iter();

        uploads
            .map(|upload| upload.transfer)
            .chain(self.downloads.iter().map(|one| one.download.shown(now)))
            .map(|transfer| transfer.words)
            .collect()
    }

    pub fn choose(folder: FilePath, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Upload".into()),
        });

        cx.spawn(async move |this, cx| {
            let Ok(chosen) = chosen.await else {
                return;
            };

            let _the_printer_may_be_gone = this.update(cx, |sending, cx| match chosen {
                Ok(Some(paths)) => Self::take(folder, paths, cx),
                Ok(None) => {}
                Err(problem) => sending.tell("No file was chosen", &problem.to_string(), cx),
            });
        })
        .detach();
    }

    pub fn take(folder: FilePath, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let looking = cx
            .background_executor()
            .spawn(async move { paths.into_iter().filter_map(look_at).collect::<Vec<_>>() });

        cx.spawn(async move |this, cx| {
            let found = looking.await;

            let _the_printer_may_be_gone = this.update(cx, |sending, cx| {
                for one in found {
                    let id = sending.uploads.add(&folder, &one.name, one.size);

                    if one.is_a_folder {
                        let refused = Err(Uploads::NO_FOLDERS.to_owned());

                        sending.uploads.end(id, refused);
                    } else {
                        sending.sources.insert(id, one.path);
                    }
                }

                sending.go_on(cx);
            });
        })
        .detach();
    }

    pub fn call_off(&mut self, id: UploadId, cx: &mut Context<Self>) {
        self.uploads.call_off(id);
        self.under_way.take_if(|(sent, _)| *sent == id);
        self.go_on(cx);
    }

    fn put_away(&mut self, cx: &mut Context<Self>) {
        self.uploads.put_away();
        self.downloads.retain(|one| !one.download.is_over());
        cx.notify();
    }

    fn answer(&mut self, is_agreed: bool, cx: &mut Context<Self>) {
        self.is_asking = false;
        self.uploads.answer(is_agreed);
        self.go_on(cx);
    }

    fn go_on(&mut self, cx: &mut Context<Self>) {
        let connection = self.controls.connection.clone();
        let connection = connection.read(cx);

        for folder in connection.read(|session| self.uploads.folders_to_read(session)) {
            connection.look_into_folder(&folder, Depth::Here);
        }

        let next = connection.read(|session| {
            self.uploads.check(session);
            self.uploads.begin_the_next(session, since_the_epoch())
        });

        self.sources.retain(|id, _| {
            self.uploads
                .get(*id)
                .is_some_and(|upload| !upload.is_over())
        });

        if let Some(upload) = next {
            self.begin(&upload, cx);
        }

        self.ask_soon(cx);
        cx.notify();
    }

    fn ask_soon(&self, cx: &mut Context<Self>) {
        if self.uploads.question().is_none() {
            return;
        }

        let (sending, window) = (cx.entity(), self.window);

        cx.defer(move |cx| {
            let _the_window_may_be_gone = window.update(cx, |_, window, cx| {
                sending.update(cx, |sending, cx| sending.ask(window, cx));
            });
        });
    }

    fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let overlays = self.controls.overlays.clone();
        let Some(question) = self.uploads.question() else {
            return;
        };

        if self.is_asking || overlays.read(cx).is_open() {
            return;
        }

        let sending = cx.entity();
        let title = question.title.clone();
        let asked = cx.new(|cx| WouldReplace::new(sending, question, cx));
        let no = asked.read(cx).no.clone();

        self.is_asking = true;
        overlays.update(cx, |overlays, cx| {
            overlays.open(title, asked, &no, window, cx);
        });
    }

    fn token(&self, cx: &mut Context<Self>) -> Result<Token, Reason> {
        self.controls.connection.update(cx, |connection, _| {
            if !connection.read(Session::needs_a_token) {
                return Ok(None);
            }

            connection
                .ask(&GetOneShotToken {})
                .map(Some)
                .map_err(|_| Reason::NotConnected)
        })
    }

    fn begin(&mut self, upload: &Upload, cx: &mut Context<Self>) {
        let id = upload.id;
        let load = Load::Upload {
            file: self.sources.get(&id).cloned().unwrap_or_default(),
            name: upload.name.clone(),
            fields: upload.fields().into(),
        };

        let carrying = self.carry(
            Upload::SENT_TO.to_owned(),
            load,
            move |sending, sent, cx| {
                sending.uploads.has_sent(id, sent);
                cx.notify();
            },
            move |sending, outcome, cx| {
                if let (Err(words), Some(upload)) = (&outcome, sending.uploads.get(id)) {
                    let title = format!("{} was not uploaded", upload.name);

                    sending.tell(&title, words, cx);
                }

                sending.uploads.end(id, outcome);
                sending.under_way.take_if(|(sent, _)| *sent == id);
                sending.go_on(cx);
            },
            cx,
        );

        self.under_way = Some((id, carrying));
    }

    pub fn fetch(path: FilePath, cx: &mut Context<Self>) {
        let place = cx.prompt_for_new_path(&where_downloads_go(), Some(path.name()));

        cx.spawn(async move |this, cx| {
            let Ok(place) = place.await else {
                return;
            };

            let _the_printer_may_be_gone = this.update(cx, |sending, cx| match place {
                Ok(Some(into)) => sending.download(&path, into, false, cx),
                Ok(None) => {}

                Err(problem) => {
                    let title = format!("{} was not downloaded", path.name());

                    sending.tell(&title, &problem.to_string(), cx);
                }
            });
        })
        .detach();
    }

    pub fn watch(&mut self, film: FilePath, cx: &mut Context<Self>) {
        let Some(films) = self.films.clone() else {
            Self::fetch(film, cx);
            return;
        };

        let (name, size) = (film.name().to_owned(), self.size_of(&film, cx));

        let looking = cx
            .background_executor()
            .spawn(async move { films.look_for(&name, size) });

        cx.spawn(async move |this, cx| {
            let found = looking.await;

            let _the_printer_may_be_gone = this.update(cx, |sending, cx| match found {
                Ok(Shelved::Here(place)) => open_with_the_player(&place, cx),

                Ok(Shelved::NotYet(into)) => {
                    let is_on_its_way = sending
                        .downloads
                        .iter()
                        .any(|one| one.into == into && !one.download.is_over());

                    if !is_on_its_way {
                        sending.download(&film, into, true, cx);
                    }
                }

                Err(problem) => {
                    let title = format!("{} cannot be played", film.name());

                    sending.tell(&title, &problem.to_string(), cx);
                }
            });
        })
        .detach();
    }

    #[cfg(test)]
    pub fn keep_films_in(&mut self, folder: PathBuf) {
        self.films = Some(FilmStore::at(folder));
    }

    fn size_of(&self, path: &FilePath, cx: &Context<Self>) -> u64 {
        self.controls.connection.read(cx).read(|session| {
            session
                .files()
                .item(path)
                .and_then(|item| item.size)
                .unwrap_or_default()
        })
    }

    fn download(
        &mut self,
        path: &FilePath,
        into: PathBuf,
        is_to_be_watched: bool,
        cx: &mut Context<Self>,
    ) {
        let size = self.size_of(path, cx);

        self.last_download += 1;

        let id = self.last_download;
        let carrying = self.carry(
            path.served_at(),
            Load::Download { into: into.clone() },
            move |sending, moved, cx| {
                sending.change_a_download(id, |one| one.download.has_moved(moved), cx);
            },
            move |sending, outcome, cx| {
                if let Err(words) = &outcome
                    && let Some(one) = sending.downloads.iter().find(|one| one.id == id)
                {
                    let title = format!("{} was not downloaded", one.download.name);

                    sending.tell(&title, words, cx);
                }

                let is_there = outcome.is_ok();

                sending.change_a_download(
                    id,
                    |one| {
                        one.download.end(outcome);
                        one.under_way = None;
                    },
                    cx,
                );

                if is_there {
                    sending.show_the_film(id, cx);
                }
            },
            cx,
        );

        self.downloads.push(Fetching {
            id,
            download: Download::new(path.name(), size, since_the_epoch()),
            under_way: Some(carrying),
            into,
            is_to_be_watched,
        });
        cx.notify();
    }

    fn show_the_film(&mut self, id: usize, cx: &mut Context<Self>) {
        let there = self
            .downloads
            .extract_if(.., |one| one.id == id && one.is_to_be_watched);

        for film in there {
            open_with_the_player(&film.into, cx);
        }

        cx.notify();
    }

    fn change_a_download(
        &mut self,
        id: usize,
        change: impl FnOnce(&mut Fetching),
        cx: &mut Context<Self>,
    ) {
        if let Some(one) = self.downloads.iter_mut().find(|one| one.id == id) {
            change(one);
            cx.notify();
        }
    }

    fn call_off_a_download(&mut self, id: usize, cx: &mut Context<Self>) {
        self.downloads.retain(|one| one.id != id);
        cx.notify();
    }

    fn carry(
        &self,
        path: String,
        load: Load,
        has_moved: impl Fn(&mut Self, u64, &mut Context<Self>) + 'static,
        has_ended: impl FnOnce(&mut Self, Result<(), String>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let token = self.token(cx);
        let has_moved = Rc::new(has_moved);

        cx.spawn(async move |this, cx| {
            let path = match token {
                Ok(None) => Ok(path),
                Ok(Some(asked)) => match asked.answer().await {
                    Ok(token) => Ok(with_token(&path, &token)),
                    Err(_) => Err(Reason::RefusedByServer.to_string()),
                },
                Err(reason) => Err(reason.to_string()),
            };
            let carry = path.and_then(|path| {
                this.read_with(cx, |sending, cx| sending.start(path, load, cx))
                    .map_err(|_| Uploads::LOST.to_owned())?
                    .map_err(|problem| in_words(&problem))
            });

            let outcome = match carry {
                Ok(carry) => {
                    let carry = Rc::new(carry);
                    let _watching = {
                        let (this, carry) = (this.clone(), Rc::clone(&carry));
                        let has_moved = Rc::clone(&has_moved);

                        cx.spawn(async move |cx| {
                            loop {
                                cx.background_executor().timer(BETWEEN_LOOKS).await;

                                let moved = carry.moved();
                                let told =
                                    this.update(cx, |sending, cx| has_moved(sending, moved, cx));

                                if told.is_err() {
                                    return;
                                }
                            }
                        })
                    };
                    let outcome = carry.finish().await;
                    let moved = carry.moved();
                    let _the_printer_may_be_gone =
                        this.update(cx, |sending, cx| has_moved(sending, moved, cx));

                    outcome.map_err(|problem| in_words(&problem))
                }

                Err(words) => Err(words),
            };

            let _the_printer_may_be_gone =
                this.update(cx, |sending, cx| has_ended(sending, outcome, cx));
        })
    }

    fn start(&self, path: String, load: Load, cx: &gpui::App) -> Result<Carry, LinkError> {
        let (address, pass) = self.controls.connection.read(cx).is_answering_at();

        Carry::start(Haul {
            address: address.clone(),
            path,
            pass,
            load,
            silence: SILENCE,
            answers_within: ANSWERS_WITHIN,
        })
    }

    fn tell(&self, title: &str, words: &str, cx: &mut Context<Self>) {
        let notice = Notice {
            title: title.to_owned(),
            words: words.to_owned(),
        };

        self.controls.connection.update(cx, |_, cx| cx.emit(notice));
    }

    fn words(&self) -> String {
        if self.uploads.is_empty() {
            DOWNLOADS.to_owned()
        } else {
            self.uploads.words()
        }
    }
}

impl WouldReplace {
    fn new(sending: Entity<Sending>, question: Question, cx: &mut Context<Self>) -> Self {
        cx.on_release(|asked, cx| {
            let is_agreed = asked.answered.unwrap_or_default();

            asked
                .sending
                .update(cx, |sending, cx| sending.answer(is_agreed, cx));
        })
        .detach();

        Self {
            sending,
            question,
            no: cx.focus_handle().tab_stop(true),
            answered: None,
        }
    }

    fn answer(&mut self, is_agreed: bool, window: &mut Window, cx: &mut Context<Self>) {
        let overlays = self.sending.read(cx).controls.overlays.clone();

        self.answered = Some(is_agreed);
        overlays.update(cx, |overlays, cx| overlays.close(window, cx));
    }
}

impl Render for WouldReplace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (keeping, replacing) = (cx.weak_entity(), cx.weak_entity());

        let no = Button::new("no", self.question.no.clone())
            .focus(&self.no)
            .on_press(move |window, cx| {
                let _it_may_be_answered =
                    keeping.update(cx, |asked, cx| asked.answer(false, window, cx));
            });
        let yes = Button::new("yes", self.question.yes.clone())
            .look(Look::Danger)
            .on_press(move |window, cx| {
                let _it_may_be_answered =
                    replacing.update(cx, |asked, cx| asked.answer(true, window, cx));
            });

        question_body(&self.question.consequence, no, yes, Skin::of(cx))
    }
}

impl Render for Sending {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.is_empty() {
            return div().into_any_element();
        }

        let skin = Skin::of(cx);
        let now = since_the_epoch();
        let sending = cx.entity();

        let away = (!self.is_busy()).then(|| {
            let sending = sending.clone();

            Button::icon_only("put-away", "Put away", Icon::Close)
                .on_press(move |_, cx| sending.update(cx, Self::put_away))
        });
        let uploads = self.uploads.shown(now);
        let before = uploads.len();
        let uploads = uploads.into_iter().enumerate().map(|(place, upload)| {
            let sending = sending.clone();
            let call_off = move |cx: &mut gpui::App| {
                sending.update(cx, |sending, cx| sending.call_off(upload.id, cx));
            };

            transfer_line(place, &upload.transfer, call_off, skin)
        });
        let downloads = self.downloads.iter().enumerate().map(|(place, one)| {
            let (sending, id) = (sending.clone(), one.id);
            let call_off = move |cx: &mut gpui::App| {
                sending.update(cx, |sending, cx| sending.call_off_a_download(id, cx));
            };

            transfer_line(before + place, &one.download.shown(now), call_off, skin)
        });

        div()
            .id("sending")
            .debug_selector(|| "sending".to_owned())
            .role(Role::Region)
            .aria_label("Uploads and downloads")
            .occlude()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .w(px(PANEL))
            .max_h(px(TALLEST))
            .p(px(16.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(skin.border)
            .bg(skin.raised)
            .shadow_lg()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .h(px(36.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(self.words())
                    .children(away),
            )
            .child(
                div()
                    .id("sending-list")
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(uploads)
                    .children(downloads),
            )
            .into_any_element()
    }
}

pub fn transfer_line(
    place: usize,
    transfer: &ShownTransfer,
    call_off: impl Fn(&mut gpui::App) + 'static,
    skin: Skin,
) -> AnyElement {
    let name = transfer.name.clone();
    let button = transfer.can_be_called_off.then(|| {
        Button::icon_only("call-off", format!("Call off {name}"), Icon::Close)
            .on_press(move |_, cx| call_off(cx))
    });
    let progress = transfer
        .fraction
        .map(|fraction| Progress::new(name.clone(), fraction, transfer.tone));

    div()
        .id(("transfer", place))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.0))
        .min_h(px(44.0))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(div().truncate().child(name))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .text_size(px(13.0))
                        .text_color(skin.muted)
                        .child(
                            div()
                                .flex_none()
                                .size(px(8.0))
                                .rounded_full()
                                .bg(skin.tone(transfer.tone)),
                        )
                        .child(div().min_w_0().child(transfer.words.clone())),
                )
                .children(progress),
        )
        .children(button)
        .into_any_element()
}

fn in_words(problem: &LinkError) -> String {
    match problem {
        LinkError::RefusedInWords { words, .. } => words.clone(),
        problem => format::sentence(&problem.to_string()),
    }
}

fn look_at(path: PathBuf) -> Option<Found> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    let about = fs::metadata(&path).ok();

    Some(Found {
        name,
        size: about.as_ref().map_or(0, fs::Metadata::len),
        is_a_folder: about.is_some_and(|about| about.is_dir()),
        path,
    })
}

fn where_downloads_go() -> PathBuf {
    let home = env::home_dir().unwrap_or_else(env::temp_dir);
    let downloads = home.join(DOWNLOADS);

    if Path::is_dir(&downloads) {
        downloads
    } else {
        home
    }
}
