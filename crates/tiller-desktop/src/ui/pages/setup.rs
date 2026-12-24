use gpui::{
    AnyElement, ClipboardItem, Context, Div, Entity, FocusHandle, FontWeight, IntoElement, Render,
    Role, ScrollHandle, Window, div, point, prelude::*, px,
};
use tiller_client::{
    Action, KampRow, Page, SetupBlank, SetupHead, SetupRow, SetupTick, SetupWork, ShownChange,
    StartLines, Topic,
};

use super::{state_line, title};
use crate::{
    connection::{Connection, Feed, Watch},
    desk::Desk,
    ui::{
        controls::{ActionButton, Controls},
        parts::{
            button::{Button, Look},
            card::Card,
            changed_lines::ChangedLines,
            empty::Empty,
            icon::Icon,
            tick::Tick,
        },
        skin::Skin,
    },
};

const WIDEST: f32 = 960.0;
const WIDEST_WORDS: f32 = 620.0;
const GAP: f32 = 16.0;
const BARE_PADDING: f32 = 15.0;
const NAME: f32 = 200.0;
const STATE: f32 = 144.0;
const ROWS_IN_ONE_LINE_FROM: f32 = 900.0;
const NOT_YET: f32 = 0.6;

pub struct Setup {
    connection: Entity<Connection>,
    desk: Entity<Desk>,
    scroll: ScrollHandle,
    inside: FocusHandle,
    back: FocusHandle,
    blank: Watch<Option<SetupBlank>>,
    told: Watch<Told>,
    head_shown: Option<SetupHead>,
    changes: Vec<(String, Entity<ChangedLines>)>,
    start: Option<Entity<ChangedLines>>,
    copied: Option<StartLines>,
    work: Entity<ActionButton>,
    restart: Entity<ActionButton>,
    #[cfg(test)]
    pub times_drawn: usize,
}

#[derive(Clone, PartialEq)]
struct Told {
    head: Option<SetupHead>,
    rows: Vec<SetupRow>,
    notes: Vec<String>,
    ticks: Vec<SetupTick>,
    changes: Vec<ShownChange>,
    is_behind: bool,
    kamp: Vec<KampRow>,
    start: Option<StartLines>,
    work: Action,
}

impl Setup {
    pub fn new(
        controls: &Controls,
        desk: &Entity<Desk>,
        scroll: ScrollHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let connection = &controls.connection;
        let button = |action, cx: &mut Context<Self>| {
            cx.new(|cx| ActionButton::new(controls.clone(), action, Look::Primary, cx))
        };
        let back = cx.focus_handle().tab_stop(true);

        connection.read(cx).read_setup();
        window.focus(&back, cx);
        cx.observe_in(&cx.entity(), window, |setup, _, window, cx| {
            setup.look_again(window, cx);
        })
        .detach();

        let told = Watch::new(connection, Feed::Topic(Topic::Setup), cx, told);
        let work = told.get().work.clone();

        let mut setup = Self {
            blank: Watch::new(connection, Feed::Printer, cx, SetupBlank::of),
            told,
            head_shown: None,
            changes: Vec::new(),
            start: None,
            copied: None,
            work: button(work, cx),
            restart: button(Action::RestartKlipper, cx),
            connection: connection.clone(),
            desk: desk.clone(),
            scroll,
            inside: cx.focus_handle(),
            back,
            #[cfg(test)]
            times_drawn: 0,
        };

        setup.look_again(window, cx);
        setup
    }

    fn look_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let told = self.told.get().clone();

        if self.head_shown != told.head {
            let tells_an_outcome = told.head.as_ref().is_some_and(|head| head.tells_an_outcome);

            if tells_an_outcome {
                self.go_to_the_top(window, cx);
            }

            self.head_shown = told.head;
        }

        let mut known = std::mem::take(&mut self.changes);

        for change in told.changes {
            let place = known.iter().position(|(path, _)| *path == change.path);
            let lines = if let Some(place) = place {
                let (_, lines) = known.swap_remove(place);

                lines.update(cx, |shown, cx| shown.show(&change.lines, cx));
                lines
            } else {
                cx.new(|cx| {
                    ChangedLines::new(ShownChange::label_of(&change.path), change.lines, cx)
                })
            };

            self.changes.push((change.path, lines));
        }

        self.start = told
            .start
            .filter(|start| !start.lines.is_empty())
            .map(|start| match self.start.take() {
                Some(lines) => {
                    lines.update(cx, |shown, cx| shown.show(&start.lines, cx));
                    lines
                }

                None => cx.new(|cx| ChangedLines::new(start.label(), start.lines, cx)),
            });
        self.work.update(cx, |button, cx| {
            button.turn_into(told.work, SetupWork::LABEL, cx);
        });
    }

    fn go_to_the_top(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.scroll.set_offset(point(px(0.0), px(0.0)));

        if self.inside.contains_focused(window, cx) {
            window.focus(&self.back, cx);
        }
    }

    fn nothing_to_show(&self, blank: &SetupBlank) -> Empty {
        let connection = self.connection.clone();
        let again = Button::new("again", "Try again")
            .on_press(move |_, cx| connection.read(cx).read_setup_again());

        Empty::new(Icon::Machine, blank.title, blank.words.clone())
            .when(blank.can_try_again, |empty| empty.child(again))
    }

    fn head(&self, head: &SetupHead, skin: Skin) -> Div {
        let selector = head.headline;
        let says = div()
            .id("how it stands")
            .debug_selector(|| selector.to_owned())
            .role(Role::Status)
            .aria_label(format!("{}. {}", head.headline, head.words))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .max_w(px(WIDEST_WORDS))
            .child(
                state_line(head.headline, head.tone, skin)
                    .text_size(px(15.0))
                    .text_color(skin.text)
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .when(!head.words.is_empty(), |says| {
                says.child(head.words.clone())
            });

        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .p(px(16.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(skin.border)
            .bg(skin.panel)
            .child(says)
            .when(head.offers_a_restart, |head| {
                head.child(div().flex().child(self.restart.clone()))
            })
    }

    fn changing(&self, told: &Told, skin: Skin) -> Card {
        if told.ticks.is_empty() {
            return Card::new(SetupTick::TITLE).child(SetupTick::NOTHING);
        }

        let ticks = told.ticks.iter().map(|tick| {
            let connection = self.connection.clone();
            let step = tick.step.clone();

            Tick::new(
                format!("{:?} {}", step.kind, step.name),
                tick.words.clone(),
                tick.is_on,
                move |is_on, _, cx| connection.read(cx).tick_a_step(&step, is_on),
            )
            .note(tick.note.clone())
            .refused(tick.refused.clone())
        });

        let changes = self
            .changes
            .iter()
            .zip(&told.changes)
            .map(|((path, lines), change)| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(12.0))
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(path.clone()))
                            .child(div().text_color(skin.muted).child(change.summary.clone())),
                    )
                    .child(lines.clone())
            });
        let changes = div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .when(told.is_behind, |changes| changes.opacity(NOT_YET))
            .children(changes)
            .when(told.changes.is_empty(), |changes| {
                changes.child(div().text_color(skin.muted).child(ShownChange::NOTHING))
            });

        Card::new(SetupTick::TITLE)
            .child(div().flex().flex_col().children(ticks))
            .child(changes)
            .child(div().flex().child(self.work.clone()))
    }

    fn start_of_a_print(&self, start: &StartLines, skin: Skin, cx: &Context<Self>) -> Card {
        let is_copied = self.copied.as_ref() == Some(start);
        let page = cx.entity();

        let copying = start.copied.clone().map(|copied| {
            let kept = start.clone();
            let copy = Button::new("copy", copied.label).on_press(move |_, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copied.text.clone()));
                page.update(cx, |page, cx| {
                    page.copied = Some(kept.clone());
                    cx.notify();
                });
            });
            let told = div()
                .id("copied")
                .role(Role::Status)
                .aria_label(if is_copied { StartLines::COPIED } else { "" })
                .when(is_copied, |told| told.child(StartLines::COPIED));

            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(copy)
                        .child(told),
                )
                .child(div().text_color(skin.muted).child(copied.about))
        });

        Card::new(start.title.clone())
            .child(start.words.clone())
            .children(self.start.clone())
            .children(copying)
    }
}

fn told(session: &tiller_client::Session) -> Told {
    Told {
        head: SetupHead::of(session),
        rows: SetupRow::all(session),
        notes: session.setup().notes().to_vec(),
        ticks: SetupTick::all(session),
        changes: ShownChange::all(session),
        is_behind: session.setup().is_being_worked_out(),
        kamp: KampRow::all(session),
        start: StartLines::of(session),
        work: SetupWork::as_shown(session),
    }
}

fn row(
    name: &str,
    state: impl IntoElement,
    words: &str,
    spoken: String,
    is_wide: bool,
    skin: Skin,
) -> AnyElement {
    let selector = spoken.clone();
    let name = div()
        .font_weight(FontWeight::SEMIBOLD)
        .child(name.to_owned());
    let words = div()
        .min_w_0()
        .text_color(skin.muted)
        .child(words.to_owned());

    let row = div()
        .id(spoken.clone())
        .debug_selector(|| selector)
        .role(Role::ListItem)
        .aria_label(spoken)
        .flex();

    let row = if is_wide {
        row.gap(px(GAP))
            .child(name.flex_none().w(px(NAME)))
            .child(div().flex_none().w(px(STATE)).child(state))
            .child(words.flex_1())
    } else {
        row.flex_col()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .gap(px(GAP))
                    .child(name.min_w_0())
                    .child(div().flex_none().child(state)),
            )
            .child(words)
    };

    row.into_any_element()
}

fn rows(about: &'static str, rows: Vec<AnyElement>) -> impl IntoElement {
    div()
        .id(about)
        .role(Role::List)
        .aria_label(about)
        .flex()
        .flex_col()
        .gap(px(12.0))
        .children(rows)
}

impl Render for Setup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let is_wide = window.viewport_size().width >= px(ROWS_IN_ONE_LINE_FROM);
        let desk = self.desk.clone();
        let blank = self.blank.get();
        let told = self.told.get();

        let back = div().flex().ml(px(-BARE_PADDING)).child(
            Button::new("back", format!("← {}", Page::Machine.title()))
                .look(Look::Bare)
                .focus(&self.back)
                .on_press(move |_, cx| {
                    desk.update(cx, |desk, cx| desk.open_page(Page::Machine, cx));
                }),
        );
        let page = div()
            .track_focus(&self.inside)
            .flex()
            .flex_col()
            .gap(px(GAP))
            .max_w(px(WIDEST))
            .child(back)
            .child(title(SetupHead::TITLE));

        if let Some(blank) = &*blank {
            return page.child(self.nothing_to_show(blank));
        }

        let there = told
            .rows
            .iter()
            .map(|standing| {
                row(
                    &standing.name,
                    state_line(standing.state, standing.tone, skin),
                    &standing.words,
                    standing.in_words(),
                    is_wide,
                    skin,
                )
            })
            .collect();
        let kamp: Vec<_> = told
            .kamp
            .iter()
            .map(|setting| {
                row(
                    &setting.name,
                    setting.becomes.clone(),
                    &setting.words,
                    setting.in_words(),
                    is_wide,
                    skin,
                )
            })
            .collect();

        page.children(told.head.as_ref().map(|head| self.head(head, skin)))
            .child(
                Card::new(SetupRow::TITLE)
                    .child(rows(SetupRow::TITLE, there))
                    .children(told.notes.clone()),
            )
            .child(self.changing(&told, skin))
            .when(!kamp.is_empty(), |page| {
                page.child(Card::new(KampRow::TITLE).child(rows(KampRow::TITLE, kamp)))
            })
            .children(
                told.start
                    .as_ref()
                    .map(|start| self.start_of_a_print(start, skin, cx)),
            )
    }
}
