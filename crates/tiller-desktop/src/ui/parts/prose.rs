use gpui::{App, Font, IntoElement, RenderOnce, SharedString, StyledText, TextRun, Window};
use tiller_client::code_within;

use crate::ui::fonts::MONO;

#[derive(IntoElement)]
pub struct Prose {
    words: String,
}

impl Prose {
    pub fn of(words: impl Into<String>) -> Self {
        Self {
            words: words.into(),
        }
    }
}

impl RenderOnce for Prose {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let style = window.text_style();
        let run = |length, is_code| {
            let font = style.font();

            TextRun {
                len: length,
                font: if is_code {
                    Font {
                        family: MONO.into(),
                        ..font
                    }
                } else {
                    font
                },
                color: style.color,
                background_color: None,
                underline: None,
                strikethrough: None,
            }
        };

        let runs = code_within(&self.words)
            .map(|(part, is_code)| run(part.len(), is_code))
            .collect();
        let shown: String = code_within(&self.words).map(|(part, _)| part).collect();

        StyledText::new(SharedString::from(shown)).with_runs(runs)
    }
}
