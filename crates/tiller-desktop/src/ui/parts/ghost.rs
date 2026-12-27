use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, IntoElement, Pixels, Point,
    Render, SharedString, Window, div, prelude::*, px,
};
use tiller_client::DropWords;

use crate::ui::{
    in_hand,
    parts::{
        icon::{Glyph, Icon},
        picture::Picture,
    },
    skin::Skin,
};

const BESIDE_THE_POINTER: f32 = 16.0;
const BELOW_THE_POINTER: f32 = 10.0;
const FACE: f32 = 44.0;
const WIDEST: f32 = 340.0;
const NARROWEST: f32 = 200.0;

pub struct Ghost {
    words: SharedString,
    icon: Icon,
    picture: Option<Entity<Picture>>,
    count: usize,
    hint: Option<&'static str>,
    held_at: Point<Pixels>,
}

impl Ghost {
    pub fn new(words: impl Into<SharedString>, icon: Icon, held_at: Point<Pixels>) -> Self {
        Self {
            words: words.into(),
            icon,
            picture: None,
            count: 1,
            hint: None,
            held_at,
        }
    }

    pub fn picture(self, picture: Option<Entity<Picture>>) -> Self {
        Self { picture, ..self }
    }

    pub fn standing_for(self, count: usize) -> Self {
        Self { count, ..self }
    }

    pub fn hint(self, hint: &'static str) -> Self {
        Self {
            hint: Some(hint),
            ..self
        }
    }

    pub fn shown(self, cx: &mut App) -> Entity<Self> {
        in_hand::let_go(cx);
        cx.new(|_| self)
    }

    fn face(&self, skin: Skin) -> AnyElement {
        let face = match &self.picture {
            Some(picture) => picture.clone().into_any_element(),

            None => div()
                .flex()
                .items_center()
                .justify_center()
                .size_full()
                .rounded(px(10.0))
                .bg(skin.hover)
                .child(Glyph::new(self.icon).colour(skin.text))
                .into_any_element(),
        };
        let badge = (self.count > 1).then(|| {
            div()
                .absolute()
                .top(px(-7.0))
                .right(px(-7.0))
                .flex()
                .items_center()
                .justify_center()
                .min_w(px(22.0))
                .h(px(22.0))
                .px(px(6.0))
                .rounded_full()
                .bg(skin.accent)
                .text_color(skin.accent_ink)
                .text_size(px(12.0))
                .font_weight(FontWeight::BOLD)
                .child(self.count.to_string())
        });

        div()
            .relative()
            .flex_none()
            .size(px(FACE))
            .child(face)
            .children(badge)
            .into_any_element()
    }
}

pub fn verdict_line(says: &DropWords, opens: bool, skin: Skin) -> AnyElement {
    let (icon, ink) = if says.is_refused {
        (Icon::Close, skin.danger)
    } else {
        (Icon::Check, skin.accent)
    };

    div()
        .flex()
        .items_center()
        .gap(px(5.0))
        .text_color(ink)
        .child(Glyph::new(icon).size(px(14.0)).colour(ink))
        .child(div().min_w_0().child(says.words.clone()))
        .when(opens, |line| {
            line.child(
                div()
                    .flex_none()
                    .text_color(skin.muted)
                    .child(format!("· {}", DropWords::HOLD_TO_OPEN)),
            )
        })
        .into_any_element()
}

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let says = in_hand::says(cx);
        let opens = in_hand::is_about_to_open(cx);

        let rim = match &says {
            Some(says) if says.is_refused => skin.danger,
            Some(_) => skin.accent,
            None => skin.border,
        };
        let line = match (&says, self.hint) {
            (Some(says), _) => Some(verdict_line(says, opens, skin)),

            (None, Some(hint)) => Some(div().text_color(skin.muted).child(hint).into_any_element()),

            (None, None) => None,
        };

        let card =
            div()
                .relative()
                .flex()
                .items_center()
                .gap(px(12.0))
                .p(px(10.0))
                .pr(px(16.0))
                .min_w(px(NARROWEST))
                .max_w(px(WIDEST))
                .rounded(px(16.0))
                .border_1()
                .border_color(rim)
                .bg(skin.raised)
                .shadow_lg()
                .text_color(skin.text)
                .child(self.face(skin))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.words.clone()),
                        )
                        .children(line.map(|line| {
                            div().text_size(px(12.0)).line_height(px(17.0)).child(line)
                        })),
                );
        let behind = (self.count > 1).then(|| {
            div()
                .absolute()
                .top(px(6.0))
                .left(px(6.0))
                .right(px(-6.0))
                .bottom(px(-6.0))
                .rounded(px(16.0))
                .border_1()
                .border_color(skin.border)
                .bg(skin.panel)
        });

        div()
            .pl(self.held_at.x + px(BESIDE_THE_POINTER))
            .pt(self.held_at.y + px(BELOW_THE_POINTER))
            .child(
                div()
                    .flex()
                    .child(div().relative().children(behind).child(card)),
            )
    }
}
