use std::{
    fs::File,
    io::{self, Read as _},
    path::{Path, PathBuf},
};

use gpui::{
    App, Context, Entity, FocusHandle, FontWeight, IntoElement, Render, Role, SharedString, Task,
    Window, div, prelude::*, px,
};
use tiller_link::{Address, Authorities, Authority};

use crate::{
    clock,
    desk::Desk,
    preferences::SavedPrinter,
    ui::{
        fonts::MONO,
        overlays::Overlays,
        parts::{
            button::{Button, Look},
            icon::Icon,
        },
        setback::Setback,
        skin::Skin,
    },
};

pub const TITLE: &str = "Certificate authority";

const CHOOSE: &str = "Choose a file…";
const KEEP: &str = "Trust it";
const TAKE_AWAY: &str = "Take away";
const BYTES_ON_A_LINE: usize = 16;

#[cfg(test)]
pub struct Picked(pub PathBuf);

#[cfg(test)]
impl gpui::Global for Picked {}

struct OwnAuthority {
    desk: Entity<Desk>,
    overlays: Entity<Overlays>,
    address: Address,
    name: String,
    kept: Authorities,
    chosen: Option<Authorities>,
    problem: Option<String>,
    back: FocusHandle,
    reading: Task<()>,
}

pub fn ask_for_an_authority(
    desk: &Entity<Desk>,
    overlays: &Entity<Overlays>,
    printer: &SavedPrinter,
    window: &mut Window,
    cx: &mut App,
) {
    let (kept, problem) = match printer.authorities() {
        Ok(kept) => (kept, None),
        Err(problem) => (Authorities::default(), Some(in_words(&problem.to_string()))),
    };

    let form = cx.new(|cx| OwnAuthority {
        desk: desk.clone(),
        overlays: overlays.clone(),
        address: printer.address.0.clone(),
        name: printer.name.clone(),
        kept,
        chosen: None,
        problem,
        back: cx.focus_handle().tab_stop(true),
        reading: Task::ready(()),
    });
    let back = form.read(cx).back.clone();

    overlays.update(cx, |overlays, cx| {
        overlays.open(
            format!("{TITLE} of {}", printer.name),
            form,
            &back,
            window,
            cx,
        );
    });
}

fn in_words(problem: &str) -> String {
    tiller_client::format::sentence(problem)
}

#[cfg(not(test))]
fn choose_a_file(cx: &mut App) -> Task<Result<Option<PathBuf>, String>> {
    let chosen = cx.prompt_for_paths(gpui::PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some("Choose".into()),
    });

    cx.background_executor().spawn(async move {
        match chosen.await {
            Ok(Ok(paths)) => Ok(paths.and_then(|paths| paths.into_iter().next())),
            Ok(Err(problem)) => Err(problem.to_string()),
            Err(_) => Ok(None),
        }
    })
}

#[cfg(test)]
fn choose_a_file(cx: &mut App) -> Task<Result<Option<PathBuf>, String>> {
    Task::ready(Ok(cx.try_global::<Picked>().map(|picked| picked.0.clone())))
}

fn read_a_file(path: &Path) -> io::Result<Vec<u8>> {
    let mut file = Vec::new();
    let one_too_many = Authorities::LARGEST_FILE as u64 + 1;

    File::open(path)?
        .take(one_too_many)
        .read_to_end(&mut file)?;

    Ok(file)
}

fn authorities_in(path: &Path) -> Result<Authorities, String> {
    let file =
        read_a_file(path).map_err(|problem| format!("The file could not be read: {problem}."))?;

    Authorities::read(&file, clock::since_the_epoch())
        .map_err(|problem| in_words(&problem.to_string()))
}

pub(crate) fn pick_authorities(cx: &mut App) -> Task<Option<Result<Authorities, String>>> {
    let chosen = choose_a_file(cx);

    cx.background_executor().spawn(async move {
        match chosen.await {
            Ok(Some(path)) => Some(authorities_in(&path)),
            Ok(None) => None,
            Err(problem) => Some(Err(in_words(&problem))),
        }
    })
}

impl OwnAuthority {
    fn choose(&mut self, cx: &mut Context<Self>) {
        let picked = pick_authorities(cx);

        self.reading = cx.spawn(async move |this, cx| {
            let found = picked.await;

            let _the_dialog_may_be_gone = this.update(cx, |form, cx| {
                match found {
                    Some(Ok(authorities)) => {
                        form.chosen = Some(authorities);
                        form.problem = None;
                    }

                    Some(Err(words)) => {
                        form.chosen = None;
                        form.problem = Some(words);
                    }

                    None => {}
                }

                cx.notify();
            });
        });
    }

    fn keep(&mut self, authorities: &Authorities, window: &mut Window, cx: &mut Context<Self>) {
        self.overlays
            .update(cx, |overlays, cx| overlays.close(window, cx));
        self.desk.update(cx, |desk, cx| {
            desk.trust_the_authorities(&self.address, authorities, cx);
        });
    }
}

impl Render for OwnAuthority {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let form = cx.entity();
        let overlays = self.overlays.clone();
        let chosen = self.chosen.clone();
        let is_kept = !self.kept.is_empty();

        let shown = chosen.as_ref().unwrap_or(&self.kept);
        let what_for = format!(
            "For a proxy at home with a certificate of your own making. tiller trusts it for {} at \
             its address at home and nowhere else.",
            self.name
        );

        let back = Button::new("back", "Back")
            .focus(&self.back)
            .on_press(move |window, cx| {
                overlays.update(cx, |overlays, cx| overlays.close(window, cx));
            });
        let choosing = form.clone();
        let choose = Button::new("choose-authority", CHOOSE)
            .look(if chosen.is_none() && !is_kept {
                Look::Primary
            } else {
                Look::Plain
            })
            .on_press(move |_, cx| choosing.update(cx, OwnAuthority::choose));
        let taking = form.clone();
        let take_away = (chosen.is_none() && is_kept).then(|| {
            Button::new("take-authority-away", TAKE_AWAY)
                .look(Look::Danger)
                .on_press(move |window, cx| {
                    taking.update(cx, |form, cx| {
                        form.keep(&Authorities::default(), window, cx);
                    });
                })
        });
        let keep = chosen.clone().map(|chosen| {
            Button::new("keep-authority", KEEP)
                .look(Look::Primary)
                .on_press(move |window, cx| {
                    form.update(cx, |form, cx| form.keep(&chosen, window, cx));
                })
        });

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(div().text_color(skin.muted).child(what_for))
            .children(
                shown
                    .listed()
                    .iter()
                    .map(|authority| entry(authority, skin)),
            )
            .children(
                self.problem
                    .clone()
                    .map(|words| Setback::new(Icon::Warning, words, "")),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap(px(8.0))
                    .child(back)
                    .children(take_away)
                    .child(choose)
                    .children(keep),
            )
    }
}

fn entry(authority: &Authority, skin: Skin) -> impl IntoElement + use<> {
    let selector = format!("authority {}", authority.name);
    let holds = clock::day_of(authority.until).map(|day| format!("Holds until {day}"));
    let bytes: Vec<_> = authority.fingerprint.split(':').collect();
    let lines = bytes
        .chunks(BYTES_ON_A_LINE)
        .map(|line| SharedString::from(line.join(":")));

    div()
        .id(SharedString::from(authority.fingerprint.clone()))
        .debug_selector(|| selector)
        .role(Role::Group)
        .aria_label(authority.name.clone())
        .flex()
        .flex_col()
        .gap(px(4.0))
        .p(px(12.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(skin.border)
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(authority.name.clone()),
        )
        .children(holds)
        .child(
            div()
                .text_size(px(12.0))
                .text_color(skin.muted)
                .child("SHA-256 fingerprint"),
        )
        .child(
            div()
                .font_family(MONO)
                .text_size(px(12.0))
                .children(lines.map(|line| div().child(line))),
        )
}
