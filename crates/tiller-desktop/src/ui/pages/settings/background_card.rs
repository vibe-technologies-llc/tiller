use gpui::{
    App, Context, Entity, FontWeight, IntoElement, Render, SharedString, Task, Window, div,
    prelude::*, px,
};
use tiller_client::{TidingKind, format};

use super::{a_row, quiet};
use crate::{
    autostart::Standing,
    desk::Desk,
    error::tell,
    preferences::{Background, Scrollbars, StopPress},
    ui::{
        parts::{card::Card, choice::Choice, switch::Switch},
        skin::Skin,
    },
};

const TITLE: &str = "On this computer";
const STAY: &str = "Stay in the tray";
const HOW_IT_STAYS: &str = "Closing the window leaves tiller in the tray, where it follows your printers and tells you \
     about their prints. Quit in the tray's menu ends it.";
const NO_TRAY: &str = "This desktop shows no tray, so closing the window ends tiller";
const START: &str = "Start when you log in";
const HOW_IT_STARTS: &str = "Starts tiller in the tray with no window when you log in. Needs “Stay in the tray” and a \
     tray on this desktop; without either, the window opens instead.";
const NEEDS_THE_TRAY: &str = "Only with “Stay in the tray”";
const CHECKING_AUTOSTART: &str = "Checking the startup entry";
const SAVING_AUTOSTART: &str = "Updating the startup entry";
const FOREIGN_REFUSAL: &str = "Another startup entry is already there";
const FOREIGN_WORDS: &str = "Your autostart folder already has a tiller.desktop that tiller did not write, so it is left alone.";
const OPENS_ITS_WINDOW: &str =
    "“Stay in the tray” is off, so tiller opens its window when you log in.";
const TELL: &str = "Tell about prints";
const HOW_IT_TELLS: &str = "As a notification of this computer, for every printer in your list. Nothing leaves the \
     computer. What you do in this window yourself is not told.";
const SCROLLBARS: &str = "Scrollbars";
const HOW_THEY_HIDE: &str = "Auto-hide shows one while you scroll or point at it. Turned off, you still scroll with the wheel and the \
     keyboard.";
const STOP: &str = "Emergency stop button";
const HOW_IT_STOPS: &str = "Ask first shows a question before the button stops the printer. Shift+Esc and the tray's menu \
     always stop at once.";
const NOTHING_IS_TOLD: &str = "Only with “Tell about prints”";

pub struct BackgroundCard {
    desk: Entity<Desk>,
    autostart: AutostartView,
    autostart_task: Option<Task<()>>,
}

enum AutostartView {
    Reading,
    Known {
        standing: Standing,
        problem: Option<String>,
    },
    Unread(String),
}

impl BackgroundCard {
    pub fn new(desk: Entity<Desk>, cx: &mut Context<Self>) -> Self {
        cx.observe(&desk, |_, _, cx| cx.notify()).detach();

        let autostart = desk.read(cx).autostart().clone();
        let autostart_task = autostart.is_offered().then(|| {
            cx.spawn(async move |this, cx| {
                let read = cx.background_spawn(async move { autostart.read() }).await;

                let _the_card_may_be_gone = this.update(cx, |card, cx| {
                    card.autostart_task = None;
                    card.autostart = match read {
                        Ok(standing) => AutostartView::Known {
                            standing,
                            problem: None,
                        },

                        Err(problem) => {
                            tell(&problem);
                            AutostartView::Unread(format::sentence(&problem.to_string()))
                        }
                    };
                    cx.notify();
                });
            })
        });

        Self {
            desk,
            autostart: AutostartView::Reading,
            autostart_task,
        }
    }

    fn switch(
        &self,
        id: impl Into<gpui::ElementId>,
        label: &'static str,
        is_on: bool,
        change: impl Fn(&mut Background, bool) + 'static,
    ) -> Switch {
        let desk = self.desk.clone();

        Switch::new(id, label, is_on, move |is_on, _, cx| {
            desk.update(cx, |desk, cx| {
                desk.change_the_background(|background| change(background, is_on), cx);
            });
        })
        .named_beside()
    }

    fn scrollbars(&self, skin: Skin, cx: &Context<Self>) -> impl IntoElement + use<> {
        let desk = self.desk.clone();
        let now = desk.read(cx).scrollbars();

        a_choice(
            "scrollbars",
            SCROLLBARS,
            HOW_THEY_HIDE,
            Scrollbars::ALL.map(|one| (one, one.label())),
            now,
            move |chosen, cx| desk.update(cx, |desk, cx| desk.show_scrollbars(chosen, cx)),
            skin,
        )
    }

    fn stop_press(&self, skin: Skin, cx: &Context<Self>) -> impl IntoElement + use<> {
        let desk = self.desk.clone();
        let now = desk.read(cx).stop_press();

        a_choice(
            "stop-press",
            STOP,
            HOW_IT_STOPS,
            StopPress::ALL.map(|one| (one, one.label())),
            now,
            move |chosen, cx| desk.update(cx, |desk, cx| desk.change_the_stop_press(chosen, cx)),
            skin,
        )
    }

    fn set_autostart(&mut self, is_on: bool, cx: &mut Context<Self>) {
        if self.autostart_task.is_some() {
            return;
        }

        let autostart = self.desk.read(cx).autostart().clone();

        self.autostart_task = Some(cx.spawn(async move |this, cx| {
            let changed = cx
                .background_spawn(async move { autostart.set(is_on) })
                .await;

            let _the_card_may_be_gone = this.update(cx, |card, cx| {
                card.autostart_task = None;
                card.autostart = match changed {
                    Ok(standing) => AutostartView::Known {
                        standing,
                        problem: None,
                    },

                    Err(problem) => {
                        tell(&problem);

                        if problem.is_foreign_autostart() {
                            AutostartView::Known {
                                standing: Standing::Foreign,
                                problem: None,
                            }
                        } else {
                            let standing = match &card.autostart {
                                AutostartView::Known { standing, .. } => *standing,
                                AutostartView::Reading | AutostartView::Unread(_) => Standing::Off,
                            };

                            AutostartView::Known {
                                standing,
                                problem: Some(format::sentence(&problem.to_string())),
                            }
                        }
                    }
                };
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn autostart_row(
        &self,
        stays_in_the_tray: bool,
        skin: Skin,
        cx: &Context<Self>,
    ) -> Option<(impl IntoElement, Option<gpui::Div>)> {
        if !self.desk.read(cx).autostart().is_offered() {
            return None;
        }

        let is_busy = self.autostart_task.is_some();
        let (is_on, refused, note): (bool, Option<SharedString>, Option<gpui::Div>) =
            match &self.autostart {
                AutostartView::Reading => (false, Some(CHECKING_AUTOSTART.into()), None),

                AutostartView::Unread(words) => (
                    false,
                    Some(words.clone().into()),
                    Some(note_line(words.clone(), skin.muted)),
                ),

                AutostartView::Known {
                    standing: Standing::Foreign,
                    ..
                } => (
                    false,
                    Some(FOREIGN_REFUSAL.into()),
                    Some(note_line(FOREIGN_WORDS.to_owned(), skin.muted)),
                ),

                AutostartView::Known {
                    standing: Standing::Off,
                    problem,
                } => {
                    let refused = if is_busy {
                        Some(SAVING_AUTOSTART.into())
                    } else if !stays_in_the_tray {
                        Some(NEEDS_THE_TRAY.into())
                    } else {
                        None
                    };
                    let note = problem
                        .as_ref()
                        .map(|words| note_line(words.clone(), skin.danger));

                    (false, refused, note)
                }

                AutostartView::Known {
                    standing: Standing::On,
                    problem,
                } => {
                    let refused = is_busy.then(|| SAVING_AUTOSTART.into());
                    let note = problem
                        .as_ref()
                        .map(|words| note_line(words.clone(), skin.danger))
                        .or_else(|| {
                            (!stays_in_the_tray)
                                .then(|| note_line(OPENS_ITS_WINDOW.to_owned(), skin.muted))
                        });

                    (true, refused, note)
                }
            };

        let card = cx.entity();
        let switch = Switch::new("autostart", START, is_on, move |is_on, _, cx| {
            card.update(cx, |card, cx| card.set_autostart(is_on, cx));
        })
        .named_beside()
        .refused(refused);

        Some((a_row(START, HOW_IT_STARTS, switch, skin), note))
    }
}

impl Render for BackgroundCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let desk = self.desk.read(cx);
        let background = desk.background().clone();
        let has_a_tray = desk.has_a_tray();

        let has_none = background.stays_in_the_tray && !has_a_tray;

        let stay = (!cfg!(target_os = "macos")).then(|| {
            let switch = self.switch(
                "stay",
                STAY,
                background.stays_in_the_tray,
                |background, is_on| background.stays_in_the_tray = is_on,
            );

            a_row(STAY, HOW_IT_STAYS, switch, skin)
        });
        let (autostart, autostart_note) = self
            .autostart_row(background.stays_in_the_tray, skin, cx)
            .map_or((None, None), |(row, note)| (Some(row), note));
        let tell = self.switch("tell", TELL, background.tells, |background, is_on| {
            background.tells = is_on;
        });
        let kinds = TidingKind::ALL
            .into_iter()
            .enumerate()
            .map(|(index, kind)| {
                let switch = self
                    .switch(
                        ("tell-kind", index),
                        kind.label(),
                        background.is_told(kind),
                        move |background, is_on| background.tell(kind, is_on),
                    )
                    .refused((!background.tells).then_some(NOTHING_IS_TOLD));

                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(16.0))
                    .pl(px(16.0))
                    .child(div().flex_1().min_w_0().child(kind.label()))
                    .child(div().flex_none().child(switch))
            });

        Card::new(TITLE)
            .children(stay)
            .children(
                (has_none && !cfg!(target_os = "macos"))
                    .then(|| quiet(format!("{NO_TRAY}."), skin)),
            )
            .children(autostart)
            .children(autostart_note)
            .child(a_row(TELL, HOW_IT_TELLS, tell, skin))
            .children(kinds.collect::<Vec<_>>())
            .child(self.stop_press(skin, cx))
            .child(self.scrollbars(skin, cx))
    }
}

fn a_choice<T: Copy + PartialEq + 'static, const N: usize>(
    id: &'static str,
    name: &'static str,
    words: &'static str,
    offered: [(T, &'static str); N],
    now: T,
    choose: impl Fn(T, &mut App) + 'static,
    skin: Skin,
) -> impl IntoElement {
    let chosen = offered.iter().position(|(one, _)| *one == now);
    let choice = Choice::new(
        id,
        name,
        offered.map(|(_, label)| label),
        chosen.unwrap_or_default(),
        move |index, _, cx| choose(offered[index].0, cx),
    )
    .segmented();

    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(div().font_weight(FontWeight::MEDIUM).child(name))
                .child(choice),
        )
        .child(quiet(words, skin))
}

fn note_line(words: String, colour: gpui::Rgba) -> gpui::Div {
    let selector = words.clone();

    div()
        .debug_selector(move || selector)
        .text_size(px(13.0))
        .text_color(colour)
        .child(words)
}
