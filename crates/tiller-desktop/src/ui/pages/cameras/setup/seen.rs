use gpui::{
    Context, Entity, IntoElement, Pixels, Render, Role, Window, div, prelude::*, px, relative,
};
use tiller_client::{CameraSetup, ShownCamera, Topic};

use crate::{
    connection::{Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        pages::cameras::{
            eyes::Eyes,
            live::{LivePicture, Reshaped},
            tile::{buttons, standing},
        },
        parts::button::Look,
        skin::Skin,
    },
};

const SHARE_ABOVE_THE_SETTINGS: f32 = 0.34;
const SHARE_BESIDE_THE_WORDS: f32 = 0.6;
const AROUND_THE_PICTURE: f32 = 354.0;
const GAP: f32 = 12.0;

pub struct Seen {
    uid: String,
    camera: Option<ShownCamera>,
    pub picture: Entity<LivePicture>,
    news: Watch<News>,
    keep: Entity<ActionButton>,
    take_back: Entity<ActionButton>,
    #[cfg(test)]
    pub times_drawn: usize,
}

#[derive(Clone, Default, PartialEq)]
struct News {
    words: String,
    is_changed: bool,
}

impl Seen {
    pub fn new(
        controls: &Controls,
        eyes: &Entity<Eyes>,
        uid: &str,
        cx: &mut Context<Self>,
    ) -> Self {
        let picture = cx.new(|cx| LivePicture::new(eyes, uid, beside_the_settings, cx));
        let button = |action, cx: &mut Context<Self>| {
            let button = cx.new(|cx| ActionButton::new(controls.clone(), action, Look::Plain, cx));

            cx.observe(&button, |_, _, cx| cx.notify()).detach();
            button
        };

        cx.observe(eyes, |seen, eyes, cx| {
            let camera = eyes.read(cx).camera(&seen.uid).cloned();

            if seen.camera != camera {
                seen.camera = camera;
                cx.notify();
            }
        })
        .detach();
        cx.subscribe(&picture, |_, _, Reshaped, cx| cx.notify())
            .detach();
        cx.observe_self(Self::dress_the_button).detach();

        Self {
            camera: eyes.read(cx).camera(uid).cloned(),
            uid: uid.to_owned(),
            picture,
            news: Watch::new(
                &controls.connection,
                Feed::Topic(Topic::Cameras),
                cx,
                |session| {
                    CameraSetup::of(session).map_or_default(|setup| News {
                        words: setup.news,
                        is_changed: setup.is_changed,
                    })
                },
            ),
            keep: button(CameraSetup::keep(), cx),
            take_back: button(CameraSetup::take_back(), cx),
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    fn dress_the_button(&mut self, cx: &mut Context<Self>) {
        let look = if self.news.get().is_changed {
            Look::Primary
        } else {
            Look::Plain
        };

        self.keep.update(cx, |button, cx| button.dress(look, cx));
    }

    #[cfg(test)]
    pub fn news(&self) -> String {
        self.news.get().words.clone()
    }
}

fn beside_the_settings(window: &Window) -> Pixels {
    let window_of = window.viewport_size();

    if super::is_wide(window) {
        (window_of.height - px(AROUND_THE_PICTURE)).max(px(160.0))
    } else {
        window_of.height * SHARE_ABOVE_THE_SETTINGS
    }
}

impl Render for Seen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let news = self.news.get().words.clone();

        let what_is_said = div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(px(GAP))
            .children(self.camera.as_ref().map(|camera| standing(camera, skin)))
            .child(
                div()
                    .id("news")
                    .role(Role::Status)
                    .aria_label(news.clone())
                    .child(news),
            )
            .child(buttons([
                self.keep.clone().into_any_element(),
                self.take_back.clone().into_any_element(),
            ]));
        let picture = div().child(self.picture.clone());

        let card = div()
            .id("what it sees")
            .debug_selector(|| "camera and its picture".to_owned())
            .role(Role::Group)
            .aria_label(CameraSetup::PICTURE)
            .w_full()
            .flex()
            .gap(px(GAP))
            .p(px(16.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(skin.border)
            .bg(skin.panel);

        if super::is_wide(window) {
            card.flex_col().child(picture.w_full()).child(what_is_said)
        } else {
            card.child(picture.flex_none().w(relative(SHARE_BESIDE_THE_WORDS)))
                .child(what_is_said.flex_1())
        }
    }
}
