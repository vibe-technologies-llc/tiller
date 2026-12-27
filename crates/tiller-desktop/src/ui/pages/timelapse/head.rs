use gpui::{
    AnyElement, Context, Entity, FontWeight, IntoElement, Render, Role, Window, div, prelude::*,
    px, relative,
};
use tiller_client::{
    Action, Rendering, ShownSetting, TimelapseChoices, TimelapseDeed, TimelapseHead, Tone,
};

use super::settings::press;
use crate::{
    connection::{Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        parts::{
            button::Look,
            card::Card,
            facts::facts,
            icon::{Glyph, Icon},
            picture::Picture,
            progress::Progress,
            switch::Switch,
        },
        skin::Skin,
    },
};

const COLUMNS_OF_FACTS: u16 = 4;
const SHAPE_OF_A_PICTURE: f32 = 16.0 / 9.0;
const MAKING: &str = "Making the video";

pub struct Head {
    controls: Controls,
    switch: Watch<Option<ShownSetting>>,
    said: Watch<Option<TimelapseHead>>,
    picture: Entity<Picture>,
    deeds: [(Action, Entity<ActionButton>); 2],
    #[cfg(test)]
    pub times_drawn: usize,
}

impl Head {
    pub fn new(controls: &Controls, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;
        let deeds = [TimelapseDeed::Render, TimelapseDeed::SavePictures].map(|deed| {
            let action = Action::from(deed);
            let button =
                cx.new(|cx| ActionButton::new(controls.clone(), action.clone(), Look::Plain, cx));

            (action, button)
        });

        Self {
            switch: Watch::new(connection, Feed::Printer, cx, |session| {
                TimelapseChoices::of(session).map(|choices| choices.switch)
            }),
            said: Watch::new(connection, Feed::Printer, cx, TimelapseHead::of),
            picture: cx.new(|cx| {
                Picture::new(
                    connection.clone(),
                    |session| TimelapseHead::of(session)?.picture,
                    cx,
                )
                .kept_until_the_next()
            }),
            deeds,
            controls: controls.clone(),
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    fn switch(&self) -> Option<Switch> {
        let controls = self.controls.clone();
        let turn = move |is_on, window: &mut Window, cx: &mut gpui::App| {
            press(
                &controls,
                |choices| Some(choices.switch.turned(is_on)),
                window,
                cx,
            );
        };

        self.switch.get().as_ref().map(|switch| {
            Switch::new(switch.setting, switch.label, switch.is_on(), turn)
                .refused(switch.refused.clone())
        })
    }
}

impl Render for Head {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let switch = self.switch();
        let face = self.said.get().as_ref().map(|head| {
            let deeds = self
                .deeds
                .iter()
                .filter(|(action, _)| head.deeds.iter().any(|deed| deed.action == *action))
                .map(|(_, button)| button.clone().into_any_element())
                .collect();

            head_face(head, self.picture.clone().into_any_element(), deeds, skin)
        });

        Card::new(TimelapseHead::TITLE)
            .children(switch)
            .children(face)
    }
}

pub fn head_face(
    head: &TimelapseHead,
    picture: AnyElement,
    deeds: Vec<AnyElement>,
    skin: Skin,
) -> impl IntoElement + use<> {
    let picture = div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .id("the last picture")
                .role(Role::Image)
                .aria_label(head.caption.clone())
                .w_full()
                .aspect_ratio(SHAPE_OF_A_PICTURE)
                .child(picture),
        )
        .child(
            div()
                .text_size(px(13.0))
                .text_color(skin.muted)
                .child(head.caption.clone()),
        );

    div()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(says(head, skin))
        .children(
            head.rendering
                .as_ref()
                .map(|rendering| making(rendering, skin)),
        )
        .child(picture)
        .when(!head.facts.is_empty(), |face| {
            face.child(facts(
                "About the recording",
                &head.facts,
                Some(COLUMNS_OF_FACTS),
                skin.text,
                skin,
            ))
        })
        .when(!deeds.is_empty(), |face| {
            face.child(div().flex().flex_wrap().gap(px(8.0)).children(deeds))
        })
}

fn says(head: &TimelapseHead, skin: Skin) -> impl IntoElement + use<> {
    let spoken = [
        Some(head.headline.as_str()),
        Some(head.words.as_str()),
        head.trouble.as_deref(),
    ]
    .into_iter()
    .flatten()
    .filter(|words| !words.is_empty())
    .map(|words| words.trim_end_matches('.'))
    .collect::<Vec<_>>()
    .join(". ");
    let selector = head.headline.clone();
    let trouble = head.trouble.clone().map(|trouble| {
        let selector = trouble.clone();

        div()
            .debug_selector(|| selector)
            .flex()
            .items_start()
            .gap(px(8.0))
            .child(Glyph::new(Icon::Warning).colour(skin.warning))
            .child(div().flex_1().min_w_0().child(trouble))
    });

    div()
        .id("state of the time-lapse")
        .role(Role::Status)
        .aria_label(spoken)
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .debug_selector(|| selector)
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(
                    div()
                        .flex_none()
                        .size(px(8.0))
                        .rounded_full()
                        .bg(skin.tone(head.tone)),
                )
                .child(div().min_w_0().child(head.headline.clone())),
        )
        .when(!head.words.is_empty(), |says| {
            says.child(div().text_color(skin.muted).child(head.words.clone()))
        })
        .children(trouble)
}

fn making(rendering: &Rendering, skin: Skin) -> impl IntoElement + use<> {
    let selector = format!("made: {}", rendering.words);

    div()
        .debug_selector(|| selector)
        .flex()
        .items_center()
        .gap(px(12.0))
        .child(div().w(relative(1.0)).flex_1().child(Progress::new(
            MAKING,
            rendering.fraction.unwrap_or_default(),
            Tone::Good,
        )))
        .child(
            div()
                .flex_none()
                .text_color(skin.muted)
                .child(rendering.words.clone()),
        )
}
