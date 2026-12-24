mod desk;
mod drawing;
mod knobs;
mod quick;
mod strip;

use gpui::{
    Context, Div, Entity, IntoElement, Render, ScrollHandle, Window, div, point, prelude::*, px,
};
use tiller_client::{
    LightsBlank, LightsDesk, LightsSubject, Page, SceneRow, ShownLights, StageRow,
};

use self::{desk::DeskView, strip::StripRow};
pub use self::{drawing::StripDrawing, knobs::LightsKnobs, quick::QuickStrips};
use super::{dashboard::follow_what_there_is, title};
use crate::{
    connection::{Connection, Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        parts::{
            button::{Button, Look},
            card::Card,
            empty::Empty,
            glow::Glow,
            icon::Icon,
            kept::Kept,
        },
        skin::Skin,
    },
};

const TWO_COLUMNS_FROM: f32 = 1100.0;
const GAP: f32 = 20.0;

pub struct Lights {
    controls: Controls,
    blank: Watch<Option<LightsBlank>>,
    seen: Watch<Option<ShownLights>>,
    strips: Watch<Vec<String>>,
    is_editing: Watch<bool>,
    rows: Vec<Kept<StripRow>>,
    scenes: Vec<SceneLine>,
    desk: Option<Entity<DeskView>>,
    scroll: ScrollHandle,
}

struct SceneLine {
    scene: SceneRow,
    apply: Entity<ActionButton>,
    delete: Entity<ActionButton>,
}

impl Lights {
    pub fn new(controls: &Controls, scroll: ScrollHandle, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;

        connection.read(cx).read_lights();
        cx.on_release(|page, cx| page.controls.connection.read(cx).leave_the_lights())
            .detach();

        Self {
            blank: Watch::new(connection, Feed::Lights, cx, LightsBlank::of),
            seen: Watch::new(connection, Feed::Lights, cx, ShownLights::of),
            strips: Watch::new(connection, Feed::Lights, cx, |session| {
                ShownLights::of(session).map_or_default(|shown| {
                    shown.strips.into_iter().map(|strip| strip.strip).collect()
                })
            }),
            is_editing: Watch::new(connection, Feed::Lights, cx, |session| {
                LightsDesk::of(session).is_some()
            }),
            rows: Vec::new(),
            scenes: Vec::new(),
            desk: None,
            controls: controls.clone(),
            scroll,
        }
    }

    #[cfg(test)]
    pub fn times_drawn(&self, cx: &gpui::App) -> usize {
        self.rows
            .iter()
            .map(|row| row.view().read(cx).times_drawn(cx))
            .sum()
    }

    fn follow_the_desk(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_editing = *self.is_editing.get();

        if is_editing == self.desk.is_some() {
            return;
        }

        self.scroll.set_offset(point(px(0.0), px(0.0)));
        self.desk = is_editing.then(|| cx.new(|cx| DeskView::new(&self.controls, window, cx)));
    }

    fn follow_the_scenes(&mut self, cx: &mut Context<Self>) {
        let seen = self.seen.get();
        let scenes = seen.as_ref().map_or(&[][..], |seen| &seen.scenes);

        if self.scenes.iter().map(|line| &line.scene).eq(scenes) {
            return;
        }

        let lines = scenes
            .iter()
            .map(|scene| SceneLine::new(&self.controls, scene, cx))
            .collect();

        drop(seen);
        self.scenes = lines;
    }

    fn nothing_to_show(&self, blank: &LightsBlank) -> Empty {
        let connection = self.controls.connection.clone();
        let again = Button::new("again", LightsBlank::TRY_AGAIN)
            .on_press(move |_, cx| connection.read(cx).read_lights_again());

        Empty::new(Icon::Lights, blank.title, blank.words.clone())
            .when(blank.can_try_again, |empty| empty.child(again))
    }

    fn scenes(&self, seen: &ShownLights, skin: Skin) -> Card {
        let new = Button::new("new scene", ShownLights::NEW_SCENE)
            .refused(seen.new_scene_refused.clone())
            .on_press(opens(&self.controls.connection, LightsSubject::Scene(None)));
        let lines = self
            .scenes
            .iter()
            .map(|line| line.show(&self.controls.connection, skin));

        Card::new(ShownLights::SCENES)
            .when(self.scenes.is_empty(), |card| {
                card.child(quiet(ShownLights::NO_SCENES, skin))
            })
            .children(lines)
            .child(div().flex().child(new))
    }

    fn stages(&self, seen: &ShownLights, skin: Skin) -> Card {
        let change = Button::new("change the stages", ShownLights::CHANGE)
            .spoken(Some(
                format!("{}: {}", ShownLights::STAGES, ShownLights::CHANGE).into(),
            ))
            .on_press(opens(&self.controls.connection, LightsSubject::Stages));

        Card::new(ShownLights::STAGES)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .children(seen.stages.iter().map(|stage| stage_line(stage, skin))),
            )
            .child(quiet(seen.goes_out.clone(), skin))
            .child(div().flex().child(change))
    }
}

impl SceneLine {
    fn new(controls: &Controls, scene: &SceneRow, cx: &mut Context<Lights>) -> Self {
        let mut button = |label: &'static str, action: &tiller_client::Action, look| {
            let (controls, action) = (controls.clone(), action.clone());
            let spoken = format!("{label} {}", scene.name);

            cx.new(|cx| ActionButton::new(controls, action, look, cx).named(label, spoken))
        };

        Self {
            apply: button(ShownLights::SHOW, &scene.apply, Look::Plain),
            delete: button(ShownLights::DELETE, &scene.delete, Look::Bare),
            scene: scene.clone(),
        }
    }

    fn show(&self, connection: &Entity<Connection>, skin: Skin) -> impl IntoElement + use<> {
        let SceneRow { name, about, .. } = &self.scene;
        let change = Button::new(format!("change {name}"), ShownLights::CHANGE)
            .look(Look::Bare)
            .spoken(Some(format!("{} {name}", ShownLights::CHANGE).into()))
            .on_press(opens(connection, self.scene.change.clone()));

        lit_line(self.scene.glow, name, about, skin)
            .child(self.apply.clone())
            .child(change)
            .child(self.delete.clone())
    }
}

fn opens(
    connection: &Entity<Connection>,
    subject: LightsSubject,
) -> impl Fn(&mut Window, &mut gpui::App) + 'static {
    let connection = connection.clone();

    move |_, cx| connection.read(cx).open_the_lights(&subject)
}

fn stage_line(stage: &StageRow, skin: Skin) -> impl IntoElement + use<> {
    lit_line(stage.glow, stage.title, &stage.shows, skin)
}

fn lit_line(glow: Option<[u8; 3]>, name: &str, about: &str, skin: Skin) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .child(Glow::new(glow))
        .child(
            div()
                .flex_1()
                .min_w(px(140.0))
                .child(name.to_owned())
                .child(quiet(about.to_owned(), skin)),
        )
}

fn quiet(words: impl IntoElement, skin: Skin) -> Div {
    div()
        .text_size(px(13.0))
        .line_height(px(19.0))
        .text_color(skin.muted)
        .child(words)
}

fn column() -> Div {
    div().flex().flex_col().min_w_0().gap(px(GAP))
}

impl Render for Lights {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let blank = self.blank.get().clone();
        let page = column();

        if let Some(blank) = blank {
            return page
                .child(title(Page::Lights.title()))
                .child(self.nothing_to_show(&blank));
        }

        self.follow_the_desk(window, cx);

        if let Some(desk) = &self.desk {
            return page.child(desk.clone());
        }

        follow_what_there_is(
            &mut self.rows,
            &self.strips.get(),
            |row| &row.strip,
            |strip, cx| StripRow::new(&self.controls, strip, window, cx),
            cx,
        );
        self.follow_the_scenes(cx);

        let skin = Skin::of(cx);
        let page = page.child(title(Page::Lights.title()));
        let seen = self.seen.get();

        let Some(seen) = seen.as_ref() else {
            return page;
        };
        let is_wide = window.viewport_size().width >= px(TWO_COLUMNS_FROM);
        let more = [self.scenes(seen, skin), self.stages(seen, skin)];

        page.child(quiet(seen.now.clone(), skin))
            .children(self.rows.iter().map(|row| row.show(window)))
            .child(quiet(ShownLights::LASTS, skin))
            .child(div().flex().gap(px(GAP)).map(|beside| {
                if is_wide {
                    beside
                        .items_start()
                        .children(more.map(|card| div().flex_1().min_w_0().child(card)))
                } else {
                    beside.flex_col().children(more)
                }
            }))
    }
}
