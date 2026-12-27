use gpui::{
    AnyElement, App, Entity, IntoElement, RenderOnce, Role, Toggled, Window, div, prelude::*, px,
    rgb,
};
use tiller_client::{Colouring, Legend, LegendEntry, Viewer};

use super::viewing::Viewing;
use crate::ui::{
    fonts::EvenFigures as _,
    parts::{choice::Choice, reach::Reach, sight::KeepsInSight as _, toggle::Toggle},
    skin::Skin,
};

const SWATCH: f32 = 16.0;
const FAINT: f32 = 0.35;

#[derive(IntoElement)]
struct Kind {
    viewing: Entity<Viewing>,
    entry: LegendEntry,
    is_alone: bool,
}

pub fn legend(
    viewing: &Entity<Viewing>,
    legend: &Legend,
    shows_all: bool,
    colouring: Colouring,
    shows_moves: bool,
    skin: Skin,
) -> AnyElement {
    let kinds = legend.entries.iter().map(|entry| Kind {
        viewing: viewing.clone(),
        entry: entry.clone(),
        is_alone: entry.is_shown && !shows_all,
    });
    let chosen = Colouring::ALL
        .into_iter()
        .position(|known| known == colouring)
        .unwrap_or_default();

    let (choosing, turning) = (viewing.clone(), viewing.clone());
    let colourings = Choice::new(
        "colouring",
        Colouring::LABEL,
        Colouring::NAMES,
        chosen,
        move |index, _, cx| {
            choosing.update(cx, |viewing, cx| {
                viewing.change(|viewer| viewer.colour_by(Colouring::ALL[index]), cx);
            });
        },
    );
    let moves = Toggle::new("moves", Viewer::MOVES, shows_moves, move |shows, _, cx| {
        turning.update(cx, |viewing, cx| {
            viewing.change(|viewer| viewer.show_moves(shows), cx);
        });
    });

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(div().flex().child(colourings.segmented()))
        .child(div().flex().flex_col().gap(px(2.0)).children(kinds))
        .child(
            div()
                .text_size(px(13.0))
                .text_color(skin.muted)
                .child(Legend::SHOW_ALONE),
        )
        .child(div().flex().child(moves))
        .into_any_element()
}

impl RenderOnce for Kind {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let skin = Skin::of(cx);
        let id = self.entry.name.clone().into();
        let reach = Reach::of(&id, None, None, window, cx);

        let (viewing, key) = (self.viewing, self.entry.key);
        let LegendEntry {
            name,
            share,
            hue,
            is_shown,
            ..
        } = self.entry;
        let selector = name.clone();

        div()
            .id(id)
            .debug_selector(|| selector)
            .keeps_in_sight(&reach.focus)
            .role(Role::Button)
            .aria_label(format!("{name}, {share}"))
            .aria_toggled(if self.is_alone {
                Toggled::True
            } else {
                Toggled::False
            })
            .flex()
            .items_center()
            .gap(px(10.0))
            .h(px(36.0))
            .px(px(8.0))
            .rounded(px(10.0))
            .border_1()
            .cursor_pointer()
            .map(|kind| {
                if self.is_alone {
                    kind.border_color(skin.accent).bg(skin.raised)
                } else {
                    kind.border_color(gpui::transparent_black())
                }
            })
            .when(!is_shown, |kind| kind.text_color(skin.muted))
            .hover(|kind| kind.bg(skin.hover))
            .focus_visible(|kind| skin.ring(kind))
            .on_click(move |_, _, cx| {
                viewing.update(cx, |viewing, cx| {
                    viewing.change(|viewer| viewer.show_alone(key), cx);
                });
            })
            .child(
                div()
                    .flex_none()
                    .size(px(SWATCH))
                    .rounded(px(4.0))
                    .bg(rgb(hue.0))
                    .when(!is_shown, |swatch| swatch.opacity(FAINT)),
            )
            .child(div().flex_1().min_w_0().truncate().child(name))
            .child(
                div()
                    .flex_none()
                    .even_figures()
                    .text_size(px(13.0))
                    .text_color(skin.muted)
                    .child(share),
            )
    }
}
