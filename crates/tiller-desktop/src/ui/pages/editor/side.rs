use gpui::{
    AnyElement, Context, Entity, EventEmitter, FocusHandle, Focusable as _, FontWeight,
    IntoElement, Pixels, Render, Role, ScrollHandle, SharedString, Window, div, prelude::*, px,
};
use tiller_client::{Editor, FoundInstruction, ShownExplanation, ShownMistake, ShownParameter};

use super::Room;
use crate::{
    editing::Editing,
    ui::{
        fonts::MONO,
        keys::{self, BESIDE_THE_CODE},
        parts::{
            button::Button,
            card::Card,
            icon::Icon,
            prose::Prose,
            scroll::Scrollbar,
            sight::{KeepsInSight as _, ScrollsToTheFocus, a_stop},
            text_field::{TextField, TextFieldEvent},
        },
        skin::{CodeColours, Skin},
    },
};

const ROOM_FOR_A_PARAMETER: f32 = 76.0;
const BESIDE_THE_SCROLLBAR: Pixels = px(14.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    LookUp,
    Explanation,
    Mistakes,
}

pub struct BackToTheText;

pub struct Side {
    editing: Entity<Editing>,
    room: Room,
    panel: Option<Panel>,
    scroll: ScrollHandle,
    asked: Entity<TextField>,
    shown: Shown,
}

#[derive(Default, PartialEq)]
struct Shown {
    found: Vec<FoundInstruction>,
    explanation: Option<ShownExplanation>,
    mistakes: Vec<ShownMistake>,
    in_words: String,
}

impl Panel {
    const ALL: [Self; 3] = [Self::LookUp, Self::Explanation, Self::Mistakes];

    pub fn title(self) -> &'static str {
        match self {
            Self::LookUp => FoundInstruction::LABEL,
            Self::Explanation => ShownExplanation::TITLE,
            Self::Mistakes => ShownMistake::TITLE,
        }
    }
}

impl EventEmitter<BackToTheText> for Side {}

impl Side {
    pub fn new(
        editing: &Entity<Editing>,
        room: Room,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let asked = cx.new(|cx| {
            TextField::new(
                FoundInstruction::LABEL,
                FoundInstruction::PLACEHOLDER,
                window,
                cx,
            )
        });

        cx.observe(editing, |side, _, cx| side.look_again(cx))
            .detach();
        cx.subscribe(&asked, |side, _, event, cx| {
            if *event == TextFieldEvent::Changed {
                side.look_again(cx);
            }
        })
        .detach();

        let mut side = Self {
            editing: editing.clone(),
            room,
            panel: None,
            scroll: ScrollHandle::new(),
            asked,
            shown: Shown::default(),
        };

        side.look_again(cx);
        side
    }

    pub fn panel(&self) -> Option<Panel> {
        self.panel
    }

    pub fn explanation(&self) -> Option<&ShownExplanation> {
        self.shown.explanation.as_ref()
    }

    pub fn in_words(&self) -> &str {
        &self.shown.in_words
    }

    pub fn turn_over(&mut self, panel: Panel, window: &mut Window, cx: &mut Context<Self>) {
        self.panel = (self.panel != Some(panel)).then_some(panel);
        self.scroll = ScrollHandle::new();

        if self.panel == Some(Panel::LookUp) {
            window.focus(&self.first(cx), cx);
        }

        cx.notify();
    }

    pub fn uncover_the_text(&mut self, cx: &mut Context<Self>) {
        self.panel = None;
        cx.notify();
    }

    fn first(&self, cx: &Context<Self>) -> FocusHandle {
        self.asked.focus_handle(cx)
    }

    fn look_again(&mut self, cx: &mut Context<Self>) {
        let words = self.asked.read(cx).text().to_owned();
        let shown = self.editing.update(cx, |editing, _| {
            editing.look(|editor| Shown {
                found: editor.look_up(&words),
                explanation: editor.explanation(),
                mistakes: editor.mistakes(),
                in_words: editor.mistakes_in_words(),
            })
        });

        if self.shown != shown {
            self.shown = shown;
            cx.notify();
        }
    }

    fn go_back(&mut self, cx: &mut Context<Self>) {
        self.uncover_the_text(cx);
        cx.emit(BackToTheText);
    }

    fn turn(&self, cx: &mut Context<Self>, turn: impl FnOnce(&mut Editor)) {
        self.editing
            .update(cx, |editing, cx| editing.turn(cx, turn));
    }

    fn card(&self, panel: Panel, window: &mut Window, cx: &mut Context<Self>) -> Card {
        let skin = Skin::of(cx);
        let card = Card::new(panel.title()).child(match panel {
            Panel::LookUp => self.look_up(window, cx),

            Panel::Explanation => match &self.shown.explanation {
                Some(explanation) => explained(explanation, cx),
                None => quiet(skin).child(ShownExplanation::NONE).into_any_element(),
            },

            Panel::Mistakes => self.mistakes(window, cx),
        });

        if self.panel != Some(panel) || self.room.is_wide(window) {
            return card;
        }

        let side = cx.entity();

        card.tool(
            Button::icon_only("put-the-card-away", Editor::PUT_AWAY, Icon::Close)
                .on_press(move |_, cx| side.update(cx, Self::go_back)),
        )
    }

    fn look_up(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
        let skin = Skin::of(cx);
        let is_focused = self.asked.focus_handle(cx).is_focused(window);
        let has_found_nothing =
            self.shown.found.is_empty() && !self.asked.read(cx).text().trim().is_empty();

        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(36.0))
                    .px(px(12.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(if is_focused { skin.accent } else { skin.border })
                    .bg(skin.ground)
                    .child(self.asked.clone()),
            )
            .children(has_found_nothing.then(|| quiet(skin).child(FoundInstruction::NONE)))
            .child(
                div()
                    .id("looked-up")
                    .role(Role::List)
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .children(
                        self.shown
                            .found
                            .iter()
                            .enumerate()
                            .map(|(index, found)| Self::found(index, found, cx)),
                    ),
            )
            .into_any_element()
    }

    fn found(index: usize, found: &FoundInstruction, cx: &Context<Self>) -> AnyElement {
        let skin = Skin::of(cx);
        let ink = CodeColours::of(cx).ink(found.ink);
        let spoken = format!("{}: {}", FoundInstruction::PUT_IN, found.example);
        let has_an_example = found.example != found.name;
        let (side, taken) = (cx.entity(), found.clone());

        div()
            .id(index)
            .role(Role::ListItem)
            .aria_label(found.name.clone())
            .flex()
            .items_start()
            .justify_between()
            .gap(px(12.0))
            .when(index > 0, |line| {
                line.pt(px(10.0)).border_t_1().border_color(skin.border)
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .font_family(MONO)
                            .text_color(ink)
                            .child(found.name.clone()),
                    )
                    .child(Prose::of(&found.summary))
                    .when(has_an_example, |words| {
                        words.child(quiet(skin).font_family(MONO).child(found.example.clone()))
                    }),
            )
            .child(
                Button::new("put-in", FoundInstruction::PUT_IN)
                    .spoken(Some(spoken.into()))
                    .refused(found.refused())
                    .on_press(move |_, cx| {
                        side.update(cx, |side, cx| {
                            side.turn(cx, |editor| editor.put_in(&taken));
                            side.go_back(cx);
                        });
                    }),
            )
            .into_any_element()
    }

    fn mistakes(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let skin = Skin::of(cx);

        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                quiet(skin)
                    .id("found-by-the-check")
                    .role(Role::Status)
                    .child(self.shown.in_words.clone()),
            )
            .child(
                div()
                    .id("mistakes")
                    .role(Role::List)
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .children(
                        self.shown
                            .mistakes
                            .iter()
                            .map(|mistake| Self::mistake(mistake, window, cx)),
                    ),
            )
            .into_any_element()
    }

    fn mistake(mistake: &ShownMistake, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let skin = Skin::of(cx);
        let index = mistake.index;
        let (going, mending) = (cx.entity(), cx.entity());

        let place = mistake.place.clone();
        let place = if mistake.line.is_some() {
            let stop = a_stop(("place-stop", index), window, cx);

            div()
                .id("place")
                .debug_selector({
                    let place = place.clone();

                    move || place
                })
                .role(Role::Link)
                .aria_label(place.clone())
                .keeps_in_sight(&stop)
                .text_color(skin.accent)
                .cursor_pointer()
                .hover(gpui::Styled::underline)
                .focus_visible(|place| skin.ring(place))
                .on_click(move |_, _, cx| {
                    going.update(cx, |side, cx| {
                        side.turn(cx, |editor| editor.go_to_a_mistake(index));
                        side.go_back(cx);
                    });
                })
                .child(place)
                .into_any_element()
        } else {
            quiet(skin).child(place).into_any_element()
        };

        let said = format!("{}. {}.", mistake.severity, mistake.certainty);
        let fix = mistake.fix.clone().map(|label| {
            Button::new("mend", label).on_press(move |_, cx| {
                mending.update(cx, |side, cx| {
                    side.turn(cx, |editor| editor.mend(index));
                });
            })
        });

        div()
            .id(index)
            .role(Role::ListItem)
            .aria_label(mistake.title.replace('`', ""))
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(4.0))
            .when(index > 0, |line| {
                line.pt(px(10.0)).border_t_1().border_color(skin.border)
            })
            .child(
                div()
                    .w_full()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(Prose::of(&mistake.title)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(12.0))
                    .child(place)
                    .child(div().text_color(skin.tone(mistake.tone)).child(said))
                    .children(mistake.times.clone().map(|times| quiet(skin).child(times))),
            )
            .child(
                quiet(skin)
                    .w_full()
                    .min_w_0()
                    .whitespace_normal()
                    .child(Prose::of(&mistake.explanation)),
            )
            .children(fix)
            .into_any_element()
    }
}

impl Render for Side {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_wide = self.room.is_wide(window);
        let cards: Vec<_> = Panel::ALL
            .into_iter()
            .filter(|panel| is_wide || self.panel == Some(*panel))
            .map(|panel| self.card(panel, window, cx))
            .collect();

        div()
            .relative()
            .size_full()
            .key_context(BESIDE_THE_CODE)
            .on_action(cx.listener(|side, _: &keys::Dismiss, _, cx| side.go_back(cx)))
            .child(ScrollsToTheFocus::new(
                &self.scroll,
                div()
                    .id("beside")
                    .debug_selector(|| "beside".to_owned())
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .pr(BESIDE_THE_SCROLLBAR)
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .children(
                        cards
                            .into_iter()
                            .map(|card| div().flex_none().w_full().child(card)),
                    ),
            ))
            .child(Scrollbar::new("side-scrollbar", &self.scroll))
    }
}

fn quiet(skin: Skin) -> gpui::Div {
    div().text_color(skin.muted)
}

fn explained(explanation: &ShownExplanation, cx: &Context<Side>) -> AnyElement {
    let skin = Skin::of(cx);
    let ink = CodeColours::of(cx).ink(explanation.ink);
    let instead = explanation
        .instead
        .as_ref()
        .map(|words| format!("{}: {words}", ShownExplanation::INSTEAD));
    let aside = [&explanation.details, &explanation.needs];

    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .font_family(MONO)
                .text_color(ink)
                .child(explanation.title.clone()),
        )
        .child(Prose::of(&explanation.summary))
        .children(explanation.here.as_ref().map(Prose::of))
        .children(
            explanation
                .trouble
                .as_ref()
                .map(|words| div().text_color(skin.warning).child(Prose::of(words))),
        )
        .when(!explanation.parameters.is_empty(), |card| {
            card.child(
                div().flex().flex_col().gap(px(6.0)).children(
                    explanation
                        .parameters
                        .iter()
                        .map(|one| parameter(one, skin)),
                ),
            )
        })
        .children(instead.map(Prose::of))
        .children(
            aside
                .into_iter()
                .flatten()
                .map(|words| quiet(skin).child(Prose::of(words))),
        )
        .into_any_element()
}

fn parameter(one: &ShownParameter, skin: Skin) -> AnyElement {
    let value =
        (!one.value.is_empty()).then(|| quiet(skin).child(SharedString::from(one.value.clone())));

    div()
        .flex()
        .gap(px(8.0))
        .when(!one.is_given, |line| line.text_color(skin.muted))
        .child(
            div()
                .flex_none()
                .w(px(ROOM_FOR_A_PARAMETER))
                .font_family(MONO)
                .child(one.name.clone()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(Prose::of(&one.meaning))
                .children(value),
        )
        .into_any_element()
}
