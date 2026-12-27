use gpui::{Context, Div, Entity, IntoElement, Render, Role, Window, div, prelude::*, px};
use tiller_client::{ShownRun, Topic};

use super::super::quiet;
use crate::{
    connection::{Connection, Feed, Watch},
    ui::{pages::state_line, skin::Skin},
};

pub struct RunCard {
    connection: Entity<Connection>,
    state: Watch<Option<ShownRun>>,
    _steps: Watch<Option<ShownRun>>,
}

impl RunCard {
    pub fn new(connection: &Entity<Connection>, cx: &mut Context<Self>) -> Self {
        let steps = Feed::Topic(Topic::UpdateSteps);

        Self {
            connection: connection.clone(),
            state: Watch::new(connection, Feed::Printer, cx, ShownRun::of),
            _steps: Watch::new(connection, steps, cx, ShownRun::of),
        }
    }

    pub fn has_a_run(&self) -> bool {
        self.state.get().is_some()
    }
}

pub fn run_shown(run: &ShownRun, skin: Skin) -> Div {
    let headline = run.headline.clone();
    let lines = run.lines.iter().map(|line| div().child(line.clone()));
    let steps = (!run.lines.is_empty()).then(|| {
        div()
            .id("steps")
            .role(Role::List)
            .aria_label(ShownRun::STEPS)
            .flex()
            .flex_col()
            .gap(px(4.0))
            .px(px(12.0))
            .py(px(10.0))
            .rounded(px(10.0))
            .bg(skin.ground)
            .text_size(px(13.0))
            .children(lines)
    });

    div()
        .debug_selector(|| headline)
        .flex()
        .flex_col()
        .gap(px(8.0))
        .pb(px(16.0))
        .border_b_1()
        .border_color(skin.border)
        .child(state_line(run.headline.clone(), run.tone, skin))
        .when(!run.words.is_empty(), |shown| {
            shown.child(run.words.clone())
        })
        .children(run.earlier.iter().map(|words| quiet(words.clone(), skin)))
        .children(steps)
}

impl Render for RunCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let run = self.connection.read(cx).read(ShownRun::of);
        let skin = Skin::of(cx);

        div()
            .w_full()
            .children(run.map(|run| run_shown(&run, skin)))
    }
}
