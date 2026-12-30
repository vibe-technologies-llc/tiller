use gpui::{
    App, Context, Div, ElementId, Entity, FocusHandle, Focusable as _, IntoElement, Render, Role,
    Stateful, Subscription, Window, div, prelude::*, px,
};
use tiller_client::{
    DashboardCard, ShownSpool, SpoolCard, SpoolChoice, SpoolChoices, SpoolPicker, Tone,
};

use super::old_tag;
use crate::{
    connection::{Connection, Feed, Heard, Watch},
    ui::{
        controls::Controls,
        fonts::EvenFigures as _,
        parts::{
            button::{Button, Look},
            card::Card,
            labelled::Labelled,
            progress::Progress,
            sight::{KeepsInSight as _, a_stop},
            text_field::{TextField, TextFieldEvent},
        },
        skin::{Skin, paint},
    },
};

const LEFT_LABEL: &str = "Filament left on the spool";

pub struct SpoolCardView {
    controls: Controls,
    card: Watch<SpoolCard>,
    is_old: Watch<bool>,
    change: FocusHandle,
}

struct Picker {
    controls: Controls,
    field: Entity<TextField>,
    query: SpoolPicker,
    choices: SpoolChoices,
    _following: Subscription,
}

impl SpoolCardView {
    pub fn new(controls: Controls, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;

        connection.read(cx).read_spools();

        Self {
            card: Watch::new(connection, Feed::Printer, cx, SpoolCard::of),
            is_old: Watch::new(connection, Feed::Printer, cx, |session| {
                session.known().old_since.is_some()
            }),
            change: cx.focus_handle().tab_stop(true),
            controls,
        }
    }

    fn open_the_picker(&self, window: &mut Window, cx: &mut App) {
        let controls = self.controls.clone();
        let picker = cx.new(|cx| Picker::new(controls, window, cx));
        let first = picker.read(cx).field.focus_handle(cx);

        self.controls.overlays.update(cx, |overlays, cx| {
            overlays.open(SpoolPicker::TITLE, picker, &first, window, cx);
        });
    }
}

impl Render for SpoolCardView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let card = self.card.get();
        let view = cx.entity();
        let connection = self.controls.connection.clone();

        let change = Button::new("change-spool", SpoolCard::CHANGE)
            .spoken(Some(SpoolCard::CHANGE_SPOKEN.into()))
            .look(Look::Bare)
            .refused(card.change_refused.clone())
            .focus(&self.change)
            .on_press(move |window, cx| {
                let view = view.clone();

                window.defer(cx, move |window, cx| {
                    view.update(cx, |view, cx| view.open_the_picker(window, cx));
                });
            });
        let try_again = card.can_try_again.then(|| {
            div().flex().child(
                Button::new("spool-again", SpoolCard::TRY_AGAIN)
                    .look(Look::Bare)
                    .on_press(move |_, cx| connection.read(cx).read_spools_again()),
            )
        });

        Card::new(DashboardCard::Spool.title())
            .when(*self.is_old.get(), |card| card.tool(old_tag(skin)))
            .tool(change)
            .child(spool_face(&card, skin))
            .children(try_again)
    }
}

impl Picker {
    fn new(controls: Controls, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| TextField::new(SpoolPicker::SEARCH, "", window, cx));
        let query = SpoolPicker::default();

        controls
            .connection
            .update(cx, |connection, _| connection.open_the_spool_list());
        cx.on_release(|picker, cx| {
            picker
                .controls
                .connection
                .update(cx, |connection, _| connection.close_the_spool_list());
        })
        .detach();
        cx.subscribe(&field, |picker, field, event, cx| {
            if *event == TextFieldEvent::Changed {
                picker.query.search_for(field.read(cx).text().to_owned());
                picker.look_again(&picker.controls.connection.clone(), cx);
            }
        })
        .detach();

        let following = cx.subscribe(
            &controls.connection,
            |picker: &mut Self, connection, Heard(changes), cx| {
                if Feed::Printer.is_touched_by(changes) {
                    picker.look_again(&connection, cx);
                }
            },
        );
        let choices = controls
            .connection
            .read(cx)
            .read(|session| query.choices(session));

        Self {
            controls,
            field,
            query,
            choices,
            _following: following,
        }
    }

    fn look_again(&mut self, connection: &Entity<Connection>, cx: &mut Context<Self>) {
        let now = connection
            .read(cx)
            .read(|session| self.query.choices(session));

        if self.choices != now {
            self.choices = now;
            cx.notify();
        }
    }

    fn choose(&self, choice: &SpoolChoice, window: &mut Window, cx: &mut Context<Self>) {
        if !choice.is_active && self.choices.refused.is_some() {
            return;
        }

        let controls = self.controls.clone();
        let chosen = (!choice.is_active).then(|| choice.action.clone());

        window.defer(cx, move |window, cx| {
            controls
                .overlays
                .update(cx, |overlays, cx| overlays.close(window, cx));

            if let Some(action) = chosen {
                controls.press(&action, |_, _| {}, window, cx);
            }
        });
    }
}

impl Render for Picker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let picker = cx.entity();
        let connection = self.controls.connection.clone();

        let rows: Vec<_> = self
            .choices
            .rows
            .iter()
            .map(|choice| {
                let is_refused = !choice.is_active && self.choices.refused.is_some();
                let id = choice.spool.as_ref().map_or(-1, |spool| spool.id);
                let stop = a_stop(row_id(id), window, cx);
                let (picker, pressed) = (picker.clone(), choice.clone());

                spool_row(row_id(id), choice, skin)
                    .keeps_in_sight(&stop)
                    .focus_visible(|row| skin.ring(row))
                    .when(is_refused, |row| row.aria_disabled(true))
                    .when(!is_refused, |row| {
                        row.cursor_pointer()
                            .when(!choice.is_active, |row| row.hover(|row| row.bg(skin.hover)))
                    })
                    .on_click(move |_, window, cx| {
                        picker.update(cx, |picker, cx| picker.choose(&pressed, window, cx));
                    })
            })
            .collect();
        let refused = self.choices.refused.clone().map(|reason| {
            div()
                .debug_selector(|| "spools refused".to_owned())
                .text_color(skin.warning)
                .child(reason)
        });
        let words = self
            .choices
            .words
            .clone()
            .map(|words| div().text_color(skin.muted).child(words));
        let try_again = self.choices.can_try_again.then(|| {
            div().flex().child(
                Button::new("spools-again", SpoolCard::TRY_AGAIN)
                    .look(Look::Bare)
                    .on_press(move |_, cx| connection.read(cx).read_spools_again()),
            )
        });

        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(Labelled::new(SpoolPicker::SEARCH, &self.field))
            .children(refused)
            .child(div().flex().flex_col().gap(px(4.0)).children(rows))
            .children(words)
            .children(try_again)
    }
}

fn row_id(spool: i64) -> ElementId {
    ElementId::Name(format!("spool {spool}").into())
}

pub fn spool_face(card: &SpoolCard, skin: Skin) -> impl IntoElement + use<> {
    let away = card
        .away
        .map(|away| div().text_color(skin.warning).child(away));
    let spool = card.spool.as_ref().map(|spool| {
        let left = spool.left.clone().map(|left| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(div().even_figures().child(left))
                .children(
                    spool
                        .share
                        .map(|share| Progress::new(LEFT_LABEL, share, Tone::Good)),
                )
        });

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(spool_name(spool, skin))
            .children(left)
    });
    let quiet = |words: String| div().text_color(skin.muted).child(words);

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .children(away)
        .children(spool)
        .children(card.words.clone().map(quiet))
        .children(card.unreported.clone().map(quiet))
}

pub fn spool_row(id: ElementId, choice: &SpoolChoice, skin: Skin) -> Stateful<Div> {
    let title = choice
        .spool
        .as_ref()
        .map_or(SpoolPicker::NONE, |spool| spool.title.as_str());
    let selector = format!("choose {title}");
    let face = choice.spool.as_ref().map_or_else(
        || div().flex_1().child(SpoolPicker::NONE),
        |spool| {
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(12.0))
                .child(div().flex_1().min_w_0().child(spool_name(spool, skin)))
                .children(spool.left.clone().map(|left| {
                    div()
                        .flex_none()
                        .even_figures()
                        .text_size(px(12.0))
                        .text_color(skin.muted)
                        .child(left)
                }))
        },
    );
    let spoken = choice.spool.as_ref().map_or_else(
        || SpoolPicker::NONE.to_owned(),
        |spool| format!("{}, {}", spool.title, spool.about()),
    );

    div()
        .id(id)
        .debug_selector(|| selector)
        .role(Role::Button)
        .aria_label(spoken)
        .aria_selected(choice.is_active)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.0))
        .min_h(px(44.0))
        .px(px(10.0))
        .py(px(6.0))
        .rounded(px(10.0))
        .when(choice.is_active, |row| row.bg(skin.hover))
        .child(face)
        .children(choice.is_active.then(|| {
            div()
                .flex_none()
                .text_size(px(12.0))
                .text_color(skin.accent)
                .child(SpoolPicker::CHOSEN)
        }))
}

fn spool_name(spool: &ShownSpool, skin: Skin) -> impl IntoElement + use<> {
    div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .min_w_0()
        .child(swatch(spool, skin))
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(spool.title.clone())
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(skin.muted)
                        .child(spool.about()),
                ),
        )
}

fn swatch(spool: &ShownSpool, skin: Skin) -> impl IntoElement + use<> {
    let bands = spool
        .colours
        .iter()
        .map(|colour| div().flex_1().h_full().bg(paint(*colour)));

    div()
        .flex()
        .flex_none()
        .size(px(24.0))
        .overflow_hidden()
        .rounded(px(4.0))
        .border_1()
        .border_color(skin.muted)
        .when(spool.colours.is_empty(), Styled::border_dashed)
        .children(bands)
}
