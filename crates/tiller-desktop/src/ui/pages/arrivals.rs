use gpui::{App, Entity, FontWeight, IntoElement, div, prelude::*, px};
use tiller_client::{DropWords, FilePath, Icon};

use crate::{
    connection::Connection,
    ui::{
        in_hand::{self, Arriving, Held, Target, Verdict},
        parts::{ghost::verdict_line, icon::Glyph},
        skin::Skin,
    },
};

const NAMES_TOLD: usize = 3;
const CARD: f32 = 420.0;

pub fn inviting(
    connection: &Entity<Connection>,
    folder: &FilePath,
    cx: &App,
) -> Option<impl IntoElement + use<>> {
    let Some(Held::Arrivals(arriving)) = in_hand::held(cx) else {
        return None;
    };

    let skin = Skin::of(cx);
    let here = connection
        .read(cx)
        .read(|session| DropWords::uploading(session, arriving.known, folder));
    let is_aimed_at = in_hand::verdict_on(&Target::Page, cx) == Some(Verdict::Takes);

    let ink = if here.is_refused {
        skin.danger
    } else {
        skin.accent
    };
    let says = in_hand::says(cx).unwrap_or(here);

    Some(
        div()
            .debug_selector(|| "drop-place".to_owned())
            .absolute()
            .top(px(0.0))
            .bottom(px(12.0))
            .left(px(12.0))
            .right(px(12.0))
            .flex()
            .items_end()
            .justify_center()
            .pb(px(20.0))
            .rounded(px(20.0))
            .border_2()
            .border_dashed()
            .border_color(ink)
            .bg(Skin::tinted(ink, if is_aimed_at { 0.10 } else { 0.03 }))
            .child(card(&arriving, &says, skin, cx)),
    )
}

fn card(arriving: &Arriving, says: &DropWords, skin: Skin, cx: &App) -> impl IntoElement + use<> {
    let names = arriving.names();
    let more = names.len().saturating_sub(NAMES_TOLD);
    let ink = if says.is_refused {
        skin.danger
    } else {
        skin.accent
    };

    let face = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(56.0))
        .rounded(px(14.0))
        .bg(Skin::tinted(ink, 0.18))
        .child(
            Glyph::new(if says.is_refused {
                Icon::Warning
            } else {
                Icon::Upload
            })
            .size(px(28.0))
            .colour(ink),
        );
    let names = names.into_iter().take(NAMES_TOLD).map(|name| {
        div()
            .w_full()
            .truncate()
            .font_weight(FontWeight::SEMIBOLD)
            .child(name)
    });
    let small = || {
        div()
            .text_size(px(13.0))
            .line_height(px(19.0))
            .text_color(skin.muted)
    };

    div()
        .flex()
        .items_center()
        .gap(px(16.0))
        .w(px(CARD))
        .max_w_full()
        .p(px(16.0))
        .rounded(px(20.0))
        .border_1()
        .border_color(ink)
        .bg(skin.raised)
        .shadow_lg()
        .child(face)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .children(names)
                .when(more > 0, |about| {
                    about.child(small().child(format!("and {more} more")))
                })
                .child(small().child(arriving.in_words()))
                .child(small().child(verdict_line(says, in_hand::is_about_to_open(cx), skin))),
        )
}
