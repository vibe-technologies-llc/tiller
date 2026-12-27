use std::{cell::Cell, rc::Rc, time::Duration};

use gpui::{
    AnyElement, Bounds, Context, Div, DragMoveEvent, Entity, FocusHandle, FontWeight, IntoElement,
    Pixels, Point, Render, Role, ScrollHandle, SharedString, Task, Window, canvas, div, prelude::*,
    px,
};
use tiller_client::{
    Action, Arranging, CardRow, ColumnOnScreen, ColumnWidth, DashboardCard, DashboardColumn,
    DropPlace, Icon,
};

use super::super::title;
use crate::{
    connection::{Answer, Feed, Outcome, Watch},
    ui::{
        controls::{ActionButton, Controls},
        parts::{
            button::{Button, Look},
            choice::Choice,
            ghost::Ghost,
            icon::Glyph,
            viewport::{Viewport, pixels},
        },
        skin::{Sheet as _, Skin},
    },
};

const TWO_COLUMNS_FROM: f32 = 900.0;
const ROW: f32 = 56.0;
const LINE: f32 = 2.0;
const GAP: f32 = 20.0;
const BETWEEN_PULLS: Duration = Duration::from_millis(16);

type OnDone = Rc<dyn Fn(&mut Window, &mut gpui::App)>;
type Place = Rc<Cell<Bounds<Pixels>>>;

pub struct Arranger {
    controls: Controls,
    viewport: Viewport,
    arranging: Watch<Arranging>,
    as_usual: Entity<ActionButton>,
    places: [Place; 2],
    held: Option<Held>,
    pulling: Option<Task<()>>,
    waiting: Option<Task<()>>,
    said: SharedString,
    done: FocusHandle,
    on_done: OnDone,
}

#[derive(Clone, Copy)]
struct Dragged(DashboardCard);

#[derive(Clone, Copy)]
struct Held {
    card: DashboardCard,
    at: Point<Pixels>,
}

impl Arranger {
    pub fn new(
        controls: &Controls,
        scroll: ScrollHandle,
        on_done: impl Fn(&mut Window, &mut gpui::App) + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            viewport: Viewport::new(scroll),
            arranging: Watch::new(&controls.connection, Feed::Printer, cx, Arranging::of),
            as_usual: cx.new(|cx| {
                ActionButton::new(controls.clone(), Arranging::as_usual(), Look::Bare, cx)
            }),
            controls: controls.clone(),
            places: [Place::default(), Place::default()],
            held: None,
            pulling: None,
            waiting: None,
            said: SharedString::default(),
            done: cx.focus_handle().tab_stop(true),
            on_done: Rc::new(on_done),
        }
    }

    pub fn take_the_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.done, cx);
    }

    #[cfg(test)]
    pub fn said(&self) -> &str {
        &self.said
    }

    fn press(
        &self,
        action: &Action,
        card: DashboardCard,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.waiting.is_some() {
            return;
        }

        let arranger = cx.weak_entity();
        let (controls, action) = (self.controls.clone(), action.clone());
        let on_sent = move |answer: Answer, cx: &mut gpui::App| {
            let _it_may_be_done =
                arranger.update(cx, |arranger, cx| arranger.wait_for(answer, card, cx));
        };

        window.defer(cx, move |window, cx| {
            controls.press(&action, on_sent, window, cx);
        });
    }

    fn wait_for(&mut self, answer: Answer, card: DashboardCard, cx: &mut Context<Self>) {
        self.waiting = Some(cx.spawn(async move |this, cx| {
            let outcome = answer.recv().await;

            let _it_may_be_done = this.update(cx, |arranger, cx| {
                arranger.waiting = None;

                if outcome == Ok(Outcome::Done) {
                    arranger.said = arranger
                        .arranging
                        .get()
                        .row(card)
                        .map_or_default(|row| row.in_words.clone())
                        .into();
                }

                cx.notify();
            });
        }));
    }

    fn hold(&mut self, held: Held, cx: &mut Context<Self>) {
        let is_begun = self.held.is_none();

        self.held = Some(held);
        cx.notify();

        if is_begun {
            self.pull_along(cx);
        }
    }

    fn let_go(&mut self, cx: &mut Context<Self>) {
        self.held = None;
        self.pulling = None;
        cx.notify();
    }

    fn pull_along(&mut self, cx: &mut Context<Self>) {
        self.pulling = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(BETWEEN_PULLS).await;

                let goes_on = this.update(cx, |arranger, cx| {
                    if !cx.has_active_drag() {
                        arranger.let_go(cx);
                        return false;
                    }

                    if let Some(held) = &arranger.held
                        && arranger.viewport.pull(held.at.y)
                    {
                        cx.notify();
                    }

                    true
                });

                if !goes_on.unwrap_or(false) {
                    return;
                }
            }
        }));
    }

    fn drop_place(&self) -> Option<DropPlace> {
        let at = self.held?.at;
        let arranging = self.arranging.get();
        let [first, second] = &self.places;
        let on_screen = |place: &Place, column| {
            let bounds = place.get();

            ColumnOnScreen {
                left: f32::from(bounds.left()).into(),
                top: f32::from(bounds.top()).into(),
                width: f32::from(bounds.size.width).into(),
                height: f32::from(bounds.size.height).into(),
                rows: arranging.column(column).len(),
            }
        };

        Some(DropPlace::nearest_to(
            f32::from(at.x).into(),
            f32::from(at.y).into(),
            [
                on_screen(first, DashboardColumn::First),
                on_screen(second, DashboardColumn::Second),
            ],
            ROW.into(),
        ))
    }

    fn drop(&mut self, card: DashboardCard, window: &mut Window, cx: &mut Context<Self>) {
        let place = self.drop_place();

        self.let_go(cx);

        let action = place.and_then(|place| self.arranging.get().dropped(card, place));

        if let Some(action) = action {
            self.press(&action, card, window, cx);
        }
    }

    fn column(
        &self,
        column: DashboardColumn,
        place: &Place,
        gap: Option<usize>,
        skin: Skin,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let arranging = self.arranging.get();
        let rows: Vec<_> = arranging
            .column(column)
            .iter()
            .enumerate()
            .map(|(index, row)| {
                self.row(row, skin, cx)
                    .when(index > 0, |row| row.border_t_1().border_color(skin.border))
                    .into_any_element()
            })
            .collect();
        let nothing = rows.is_empty().then(|| {
            div()
                .flex()
                .items_center()
                .min_h(px(ROW))
                .px(px(16.0))
                .text_color(skin.muted)
                .child(Arranging::EMPTY)
        });

        let place = Rc::clone(place);
        let measure = canvas(move |bounds, _, _| place.set(bounds), |_, (), _, _| {})
            .absolute()
            .size_full();
        let selector = column.title();

        div()
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .sheet(skin)
            .debug_selector(|| selector.to_owned())
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(48.0))
                    .px(px(16.0))
                    .border_b_1()
                    .border_color(skin.border)
                    .text_size(px(15.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(column.title()),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .child(measure)
                    .children(rows)
                    .children(nothing)
                    .children(gap.map(|gap| line_at(gap, skin))),
            )
    }

    fn row(&self, row: &CardRow, skin: Skin, cx: &Context<Self>) -> gpui::Stateful<Div> {
        let card = row.card;
        let is_held = self.held.is_some_and(|held| held.card == card) && cx.has_active_drag();
        let may_be_dragged = self.arranging.get().refused.is_none();

        let arranger = cx.weak_entity();
        let on_deed = move |action: &Action, window: &mut Window, cx: &mut gpui::App| {
            let _it_may_be_done = arranger.update(cx, |arranger, cx| {
                arranger.press(action, card, window, cx);
            });
        };

        arranged_card(row, on_deed, skin)
            .when(may_be_dragged, |line| {
                line.cursor_grab()
                    .on_drag(Dragged(card), move |_, held_at, _, cx| {
                        Ghost::new(card.title(), Icon::Dashboard, held_at).shown(cx)
                    })
            })
            .when(is_held, |line| {
                line.opacity(0.5)
                    .rounded(px(12.0))
                    .bg(Skin::tinted(skin.accent, 0.12))
            })
    }

    fn width(&self, skin: Skin) -> impl IntoElement + use<> {
        let arranging = self.arranging.get();
        let connection = self.controls.connection.clone();
        let chosen = ColumnWidth::ALL
            .iter()
            .position(|width| *width == arranging.width)
            .unwrap_or_default();

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(16.0))
            .child(div().text_color(skin.muted).child(Arranging::WIDTH))
            .child(
                Choice::new(
                    "width",
                    Arranging::WIDTH,
                    ColumnWidth::ALL.map(ColumnWidth::label),
                    chosen,
                    move |index, _, cx| {
                        let widen = Arranging::widen(ColumnWidth::ALL[index]);

                        connection.update(cx, |connection, cx| {
                            connection.press(&widen, cx);
                        });
                    },
                )
                .segmented()
                .refused(arranging.refused.clone()),
            )
    }
}

pub fn arranged_card(
    row: &CardRow,
    on_deed: impl Fn(&Action, &mut Window, &mut gpui::App) + Clone + 'static,
    skin: Skin,
) -> gpui::Stateful<Div> {
    let name = row.card.name();
    let selector = format!("arranged {name}");
    let deeds = row.deeds.iter().enumerate().map(|(index, deed)| {
        let (on_deed, action) = (on_deed.clone(), deed.action.clone());

        Button::icon_only(index, deed.label.clone(), deed.icon)
            .refused(deed.refused.clone())
            .on_press(move |window, cx| on_deed(&action, window, cx))
    });

    div()
        .id(name)
        .debug_selector(|| selector)
        .role(Role::Group)
        .aria_label(row.in_words.clone())
        .flex()
        .items_center()
        .w_full()
        .h(px(ROW))
        .px(px(8.0))
        .child(
            div()
                .flex()
                .flex_none()
                .justify_center()
                .w(px(24.0))
                .text_color(skin.muted)
                .child(Glyph::new(Icon::Grip)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .px(px(8.0))
                .when(row.is_hidden, |words| words.text_color(skin.muted))
                .child(div().truncate().child(row.card.title()))
                .children(row.note.map(|note| {
                    div()
                        .truncate()
                        .text_size(px(13.0))
                        .text_color(skin.muted)
                        .child(note)
                })),
        )
        .children(deeds)
}

fn line_at(gap: usize, skin: Skin) -> AnyElement {
    #[allow(clippy::cast_precision_loss)]
    let down = gap as f64 * f64::from(ROW);

    div()
        .debug_selector(|| "drop-place".to_owned())
        .absolute()
        .left_0()
        .top(pixels(down) - px(LINE / 2.0))
        .w_full()
        .h(px(LINE))
        .rounded_full()
        .bg(skin.accent)
        .into_any_element()
}

impl Render for Arranger {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_wide = window.viewport_size().width >= px(TWO_COLUMNS_FROM);
        let place = self.drop_place().filter(|_| cx.has_active_drag());
        let refused = self.arranging.get().refused.clone();
        let on_done = Rc::clone(&self.on_done);

        let [first, second] = &self.places;

        let [first, second] = [
            (DashboardColumn::First, first),
            (DashboardColumn::Second, second),
        ]
        .map(|(column, on_screen)| {
            let gap = place
                .filter(|place| place.column == column)
                .map(|place| place.gap);

            self.column(column, on_screen, gap, skin, cx)
        });

        let top = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(title(Arranging::TITLE))
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(self.as_usual.clone())
                    .child(
                        Button::new("done", Arranging::DONE)
                            .look(Look::Primary)
                            .focus(&self.done)
                            .on_press(move |window, cx| on_done(window, cx)),
                    ),
            );
        let columns = div()
            .flex()
            .gap(px(GAP))
            .when(!is_wide, Styled::flex_col)
            .when(is_wide, Styled::items_start)
            .child(first)
            .child(second);

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .on_drag_move(
                cx.listener(|arranger, event: &DragMoveEvent<Dragged>, _, cx| {
                    let held = Held {
                        card: event.drag(cx).0,
                        at: event.event.position,
                    };

                    arranger.hold(held, cx);
                }),
            )
            .on_drop(
                cx.listener(|arranger, Dragged(card): &Dragged, window, cx| {
                    arranger.drop(*card, window, cx);
                }),
            )
            .child(top)
            .child(div().text_color(skin.muted).child(Arranging::ABOUT))
            .children(refused.map(|reason| div().text_color(skin.warning).child(reason)))
            .child(columns)
            .child(self.width(skin))
            .child(
                div()
                    .id("said")
                    .role(Role::Status)
                    .aria_label(self.said.clone()),
            )
    }
}
