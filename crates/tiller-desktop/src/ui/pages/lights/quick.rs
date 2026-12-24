use gpui::{App, Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use tiller_client::{LightsDeed, Page, QuickLights, QuickStrip, SceneRow};

use crate::{
    connection::{Feed, Watch},
    desk::Desk,
    ui::{
        controls::{ActionButton, Controls},
        parts::{
            button::{Button, Look},
            switch::HeldSwitch,
        },
        skin::Skin,
    },
};

pub struct QuickStrips {
    controls: Controls,
    desk: Entity<Desk>,
    quick: Watch<Option<QuickLights>>,
    lines: Vec<QuickLine>,
}

struct QuickLine {
    strip: String,
    name: String,
    switch: Entity<HeldSwitch>,
    follow: Entity<ActionButton>,
}

impl QuickStrips {
    pub fn new(controls: &Controls, desk: &Entity<Desk>, cx: &mut Context<Self>) -> Self {
        cx.observe_self(Self::pass_on).detach();

        let mut strips = Self {
            quick: Watch::new(&controls.connection, Feed::Lights, cx, QuickLights::of),
            controls: controls.clone(),
            desk: desk.clone(),
            lines: Vec::new(),
        };

        strips.pass_on(cx);
        strips
    }

    fn pass_on(&mut self, cx: &mut Context<Self>) {
        let strips = self
            .quick
            .get()
            .as_ref()
            .map_or_default(|quick| quick.strips.clone());
        let is_the_same = self
            .lines
            .iter()
            .map(|line| (&line.strip, &line.name))
            .eq(strips.iter().map(|strip| (&strip.strip, &strip.name)));

        if !is_the_same {
            self.lines = strips.iter().map(|strip| self.line(strip, cx)).collect();
        }

        for (line, strip) in self.lines.iter().zip(&strips) {
            line.switch.update(cx, |switch, cx| {
                switch.report(strip.is_used, cx);
                switch.refuse(strip.turn_refused.clone().map(Into::into), cx);
            });
        }
    }

    fn line(&self, strip: &QuickStrip, cx: &mut Context<Self>) -> QuickLine {
        let (controls, known) = (self.controls.clone(), strip.clone());
        let connection = controls.connection.clone();
        let turn = move |is_on, _: &mut Window, cx: &mut App| {
            let action = known.turned(is_on);

            connection.update(cx, |connection, cx| connection.press(&action, cx))
        };
        let follow = LightsDeed::FollowThePrint {
            strip: strip.strip.clone(),
            part: None,
        };

        QuickLine {
            strip: strip.strip.clone(),
            name: strip.name.clone(),
            switch: cx.new(|cx| HeldSwitch::new(strip.name.clone(), strip.is_used, turn, cx)),
            follow: cx.new(|cx| {
                ActionButton::new(controls, follow.into(), Look::Bare, cx).named(
                    LightsDeed::FOLLOW,
                    format!("{}: {}", strip.name, LightsDeed::FOLLOW),
                )
            }),
        }
    }

    fn scene(&self, scene: &SceneRow) -> Button {
        let (controls, apply) = (self.controls.clone(), scene.apply.clone());

        let button = Button::new(format!("scene {}", scene.name), scene.name.clone())
            .on_press(move |window, cx| controls.press(&apply, |_, _| {}, window, cx));

        match scene.glow {
            Some(glow) => button.glowing(glow),
            None => button,
        }
    }
}

impl Render for QuickStrips {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let Some(quick) = self.quick.get().clone() else {
            return div();
        };

        let desk = self.desk.clone();
        let page = Button::new("all lights", QuickLights::PAGE)
            .look(Look::Bare)
            .on_press(move |_, cx| desk.update(cx, |desk, cx| desk.open_page(Page::Lights, cx)));

        let lines = self.lines.iter().zip(&quick.strips).map(|(line, strip)| {
            div()
                .flex()
                .flex_col()
                .child(line.switch.clone())
                .when(strip.follow.is_some(), |shown| {
                    shown.child(div().flex().child(line.follow.clone()))
                })
        });
        let scenes = quick.scenes.iter().map(|scene| self.scene(scene));

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_color(skin.muted)
                    .child(QuickLights::TITLE)
                    .child(page),
            )
            .children(lines)
            .when(!quick.scenes.is_empty(), |inside| {
                inside.child(div().flex().flex_wrap().gap(px(8.0)).children(scenes))
            })
    }
}
