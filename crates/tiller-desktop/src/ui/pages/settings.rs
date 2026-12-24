mod assistant_card;
mod clients;
mod form_dialog;
mod presets;
mod theme_editor;
mod themes;
mod units;

use gpui::{Context, Div, Entity, IntoElement, Render, Window, div, prelude::*, px};

use self::{
    assistant_card::AssistantCard, presets::PresetsCard, themes::ThemesCard, units::UnitsCard,
};
pub use self::{
    presets::{offered_line, preset_line},
    theme_editor::theme_sample,
    themes::theme_line,
};
use crate::{
    assistant::Assistant,
    desk::Desk,
    ui::{controls::Controls, parts::kept::Kept, skin::Skin},
};

const GAP: f32 = 20.0;
const TWO_COLUMNS_FROM: f32 = 1100.0;

pub struct Settings {
    of_the_printer: Option<OfThePrinter>,
    assistant: Entity<AssistantCard>,
}

struct OfThePrinter {
    themes: Kept<ThemesCard>,
    presets: Kept<PresetsCard>,
    units: Kept<UnitsCard>,
}

#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsDrawn {
    pub themes: usize,
    pub presets: usize,
    pub units: usize,
}

impl Settings {
    pub fn new(
        desk: &Entity<Desk>,
        assistant: &Entity<Assistant>,
        controls: Option<&Controls>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            of_the_printer: controls.map(|controls| OfThePrinter::new(desk, controls, cx)),
            assistant: cx.new(|cx| AssistantCard::new(desk.clone(), assistant.clone(), cx)),
        }
    }

    #[cfg(test)]
    pub fn themes(&self) -> &Entity<ThemesCard> {
        self.of_the_printer.as_ref().unwrap().themes.view()
    }

    #[cfg(test)]
    pub fn draws(&self, cx: &gpui::App) -> SettingsDrawn {
        let cards = self.of_the_printer.as_ref().unwrap();

        SettingsDrawn {
            themes: cards.themes.view().read(cx).times_drawn,
            presets: cards.presets.view().read(cx).times_drawn,
            units: cards.units.view().read(cx).times_drawn,
        }
    }
}

impl OfThePrinter {
    fn new(desk: &Entity<Desk>, controls: &Controls, cx: &mut Context<Settings>) -> Self {
        let connection = controls.connection.read(cx);

        connection.read_settings();
        connection.look_for_presets_elsewhere();

        let themes = cx.new(|cx| ThemesCard::new(desk.clone(), controls.clone(), cx));
        let presets = cx.new(|cx| PresetsCard::new(controls.clone(), cx));
        let units = cx.new(|cx| UnitsCard::new(controls.clone(), cx));

        Self {
            themes: Kept::new(themes, cx),
            presets: Kept::new(presets, cx),
            units: Kept::new(units, cx),
        }
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let is_wide = window.viewport_size().width >= px(TWO_COLUMNS_FROM);
        let column = || div().flex().flex_col().gap(px(GAP)).min_w_0();

        let Some(cards) = &self.of_the_printer else {
            return column().w_full().child(self.assistant.clone());
        };

        let themes = column().child(cards.themes.show(window));
        let others = column()
            .child(cards.presets.show(window))
            .child(cards.units.show(window))
            .child(self.assistant.clone());

        div().flex().gap(px(GAP)).map(|page| {
            if is_wide {
                page.items_start()
                    .child(themes.flex_1())
                    .child(others.flex_1())
            } else {
                page.flex_col()
                    .child(themes.w_full())
                    .child(others.w_full())
            }
        })
    }
}

fn quiet(words: impl IntoElement, skin: Skin) -> Div {
    div()
        .text_size(px(13.0))
        .text_color(skin.muted)
        .child(words)
}
