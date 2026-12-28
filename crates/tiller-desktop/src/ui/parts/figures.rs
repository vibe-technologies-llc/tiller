use gpui::{
    App, FontWeight, IntoElement, RenderOnce, Role, SharedString, Window, div, prelude::*, px,
};
use tiller_client::Figure;

use crate::ui::{fonts::EvenFigures as _, skin::Skin};

const NARROW_WINDOW: f32 = 480.0;

#[derive(IntoElement)]
pub struct Figures {
    figures: Vec<Figure>,
    columns: u16,
}

impl Figures {
    pub fn new(figures: Vec<Figure>, columns: u16) -> Self {
        Self { figures, columns }
    }
}

impl RenderOnce for Figures {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let skin = Skin::of(cx);
        let columns = if window.viewport_size().width < px(NARROW_WINDOW) {
            self.columns.min(2)
        } else {
            self.columns
        };
        let small = move || {
            div()
                .text_size(px(12.0))
                .line_height(px(18.0))
                .text_color(skin.muted)
        };

        let figures = self
            .figures
            .into_iter()
            .map(move |Figure { label, value, note }| {
                let spoken = format!("{label}: {value}. {note}");
                let selector = label.to_owned();

                div()
                    .id(SharedString::from(label))
                    .debug_selector(|| selector)
                    .role(Role::ListItem)
                    .aria_label(spoken)
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(small().truncate().child(label))
                    .child(
                        div()
                            .even_figures()
                            .text_size(px(22.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(28.0))
                            .whitespace_nowrap()
                            .child(value),
                    )
                    .when(!note.is_empty(), |figure| {
                        figure.child(small().line_clamp(2).child(note))
                    })
            });

        div()
            .id("figures")
            .role(Role::List)
            .grid()
            .grid_cols(columns)
            .gap(px(16.0))
            .children(figures)
    }
}
