use gpui::{
    Context, Entity, FocusHandle, IntoElement, Render, SharedString, Window, div, prelude::*, px,
};
use tiller_client::{LightsDesk, LightsEdit, LightsItem, LightsItems, LightsSetting};

use super::{LightsKnobs, StripDrawing, column, quiet};
use crate::{
    connection::{Connection, Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        pages::title,
        parts::{
            button::{Button, Look},
            card::Card,
            choice::Choice,
            labelled::named_above,
            slider::Slider,
        },
        pressed::spend_the_key_down,
        skin::Skin,
    },
};

const BARE_PADDING: f32 = 15.0;

pub struct DeskView {
    connection: Entity<Connection>,
    shown: Watch<Option<LightsDesk>>,
    drawings: Vec<Entity<StripDrawing>>,
    progress: Entity<Slider>,
    first: Entity<LightsKnobs>,
    groups: Vec<Entity<LightsKnobs>>,
    keep: Entity<ActionButton>,
    preview: Entity<ActionButton>,
    back: FocusHandle,
}

impl DeskView {
    pub fn new(controls: &Controls, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;
        let back = cx.focus_handle().tab_stop(true);
        let button = |action, look, cx: &mut Context<Self>| {
            let controls = controls.clone();

            cx.new(|cx| ActionButton::new(controls, action, look, cx))
        };
        let (dragged, released) = (connection.clone(), connection.clone());

        spend_the_key_down(window, cx);
        window.focus(&back, cx);
        cx.observe_self(Self::pass_on).detach();

        let mut desk = Self {
            shown: Watch::new(connection, Feed::Lights, cx, LightsDesk::of),
            drawings: Vec::new(),
            progress: cx.new(|cx| {
                let release = move |percent, _: &mut Window, cx: &mut gpui::App| {
                    released
                        .read(cx)
                        .edit_the_lights(LightsEdit::Progress(percent));
                    None
                };

                Slider::new(
                    LightsDesk::PROGRESS,
                    0.0,
                    LightsDesk::PROGRESS_SCALE,
                    "%",
                    release,
                    cx,
                )
                .while_dragged(move |percent, _, cx| {
                    dragged
                        .read(cx)
                        .edit_the_lights(LightsEdit::Progress(percent));
                })
            }),
            first: knobs(connection, cx),
            groups: Vec::new(),
            keep: button(LightsDesk::keep(), Look::Primary, cx),
            preview: button(tiller_client::LightsDeed::Preview.into(), Look::Plain, cx),
            connection: connection.clone(),
            back,
        };

        desk.pass_on(cx);
        desk
    }

    fn pass_on(&mut self, cx: &mut Context<Self>) {
        let Some(shown) = self.shown.get().clone() else {
            return;
        };

        self.drawings
            .resize_with(shown.pictures.len(), || cx.new(|_| StripDrawing::new(None)));

        for (drawing, titled) in self.drawings.iter().zip(&shown.pictures) {
            drawing.update(cx, |drawing, cx| drawing.show(titled.picture.as_ref(), cx));
        }

        if let Some(progress) = shown.progress {
            self.progress
                .update(cx, |slider, cx| slider.report(progress, cx));
        }

        let action = shown.preview();
        let label = action.label();

        self.preview
            .update(cx, |button, cx| button.turn_into(action, &label, cx));
    }

    fn fill(&mut self, shown: &LightsDesk, window: &mut Window, cx: &mut Context<Self>) {
        let connection = self.connection.clone();

        self.groups
            .resize_with(shown.groups.len(), || knobs(&connection, cx));

        let mut show = |knobs: &Entity<LightsKnobs>, settings: &[LightsSetting]| {
            knobs.update(cx, |knobs, cx| knobs.show(settings, window, cx));
        };

        show(&self.first, &shown.first);

        for (knobs, group) in self.groups.iter().zip(&shown.groups) {
            show(knobs, &group.settings);
        }
    }

    fn edits(&self, edit: LightsEdit) -> impl Fn(&mut Window, &mut gpui::App) + 'static {
        let connection = self.connection.clone();

        move |_, cx| connection.read(cx).edit_the_lights(edit.clone())
    }

    fn picture(&self, shown: &LightsDesk, skin: Skin) -> Card {
        let connection = self.connection.clone();
        let stage = shown.stage.map(|stage| {
            let choice = Choice::new(
                "stage",
                LightsDesk::STAGE,
                LightsDesk::stages(),
                stage,
                move |at, _, cx| {
                    if let Some(edit) = LightsDesk::stage_at(at) {
                        connection.read(cx).edit_the_lights(edit);
                    }
                },
            )
            .in_a_grid();

            named_above(LightsDesk::STAGE, choice, skin)
        });
        let has_titles = shown.pictures.len() > 1;

        let pictures = self
            .drawings
            .iter()
            .zip(&shown.pictures)
            .map(|(drawing, titled)| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .when(has_titles, |pictured| pictured.child(titled.title.clone()))
                    .child(drawing.clone())
            });
        let problem = shown
            .problem
            .clone()
            .map(|problem| div().text_color(skin.warning).child(problem));

        Card::new(LightsDesk::PICTURE)
            .children(stage)
            .when(shown.progress.is_some(), |card| {
                card.child(self.progress.clone())
            })
            .children(pictures)
            .children(problem)
            .child(quiet(shown.news.clone(), skin))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.0))
                    .child(self.keep.clone())
                    .child(self.preview.clone()),
            )
    }

    fn items(&self, items: &LightsItems, skin: Skin) -> impl IntoElement + use<> {
        let connection = self.connection.clone();
        let has_any = !items.rows.is_empty();
        let names = items.rows.iter().map(LightsItem::in_words);

        let choice = has_any.then(|| {
            Choice::new(
                "items",
                items.title,
                names,
                items.picked,
                move |at, _, cx| {
                    connection.read(cx).edit_the_lights(LightsEdit::Pick(at));
                },
            )
            .in_a_grid()
        });
        let add = Button::new("add", LightsDesk::ADD)
            .refused(items.add_refused.clone())
            .on_press(self.edits(LightsEdit::Add));
        let remove = Button::new("remove", LightsDesk::REMOVE)
            .look(Look::Bare)
            .on_press(self.edits(LightsEdit::Remove));

        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(items.title)
            .children(items.words.map(|words| quiet(words, skin)))
            .children(choice)
            .when(items.can_change, |inside| {
                inside.child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(add)
                        .when(has_any, |buttons| buttons.child(remove)),
                )
            })
    }
}

fn knobs(connection: &Entity<Connection>, cx: &mut Context<DeskView>) -> Entity<LightsKnobs> {
    let connection = connection.clone();

    cx.new(|_| LightsKnobs::new(move |edit, cx| connection.read(cx).edit_the_lights(edit)))
}

impl Render for DeskView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(shown) = self.shown.get().clone() else {
            return div();
        };

        self.fill(&shown, window, cx);

        let skin = Skin::of(cx);
        let connection = self.connection.clone();
        let leave = if shown.is_changed {
            SharedString::from(LightsDesk::DISCARD)
        } else {
            format!("← {}", LightsDesk::BACK).into()
        };

        let back = div().flex().ml(px(-BARE_PADDING)).child(
            Button::new("back", leave)
                .look(Look::Bare)
                .focus(&self.back)
                .on_press(move |_, cx| connection.read(cx).close_the_lights()),
        );

        let settings = Card::new(LightsDesk::SETTINGS)
            .child(self.first.clone())
            .children(shown.items.as_ref().map(|items| self.items(items, skin)));
        let groups = self
            .groups
            .iter()
            .zip(&shown.groups)
            .map(|(knobs, group)| Card::new(group.title.clone()).child(knobs.clone()));

        column()
            .child(back)
            .child(title(shown.title.clone()))
            .child(self.picture(&shown, skin))
            .child(settings)
            .children(groups)
    }
}
