mod assistant_card;
mod background_card;
mod checks;
mod clients;
pub(super) mod form_dialog;
mod notices;
mod own_tests;
mod presets;
mod theme_editor;
mod themes;
mod units;
mod users;

use gpui::{Context, Div, Entity, FontWeight, IntoElement, Render, Window, div, prelude::*, px};
use tiller_client::ShownReceivers;

use self::{
    assistant_card::AssistantCard, background_card::BackgroundCard, checks::ChecksCard,
    notices::NoticesCard, own_tests::OwnTestsCard, presets::PresetsCard, themes::ThemesCard,
    units::UnitsCard, users::Users,
};
pub use self::{
    checks::check_line,
    notices::receiver_line,
    own_tests::own_test_line,
    presets::{offered_line, preset_line},
    theme_editor::theme_sample,
    themes::theme_line,
};
use crate::{
    assistant::Assistant,
    connection::{Feed, Watch},
    desk::Desk,
    ui::{controls::Controls, parts::kept::Kept, skin::Skin},
};

const GAP: f32 = 20.0;
const TWO_COLUMNS_FROM: f32 = 1100.0;

pub struct Settings {
    of_the_printer: Option<OfThePrinter>,
    background: Entity<BackgroundCard>,
    assistant: Entity<AssistantCard>,
}

struct OfThePrinter {
    notices: Kept<NoticesCard>,
    has_notices: Watch<bool>,
    users: Kept<Users>,
    themes: Kept<ThemesCard>,
    presets: Kept<PresetsCard>,
    units: Kept<UnitsCard>,
    checks: Kept<ChecksCard>,
    own_tests: Kept<OwnTestsCard>,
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
            background: cx.new(|cx| BackgroundCard::new(desk.clone(), cx)),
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
        connection.read_receivers();
        connection.look_for_presets_elsewhere();

        let users = cx.new(|cx| Users::new(controls.clone(), cx));
        let themes = cx.new(|cx| ThemesCard::new(desk.clone(), controls.clone(), cx));
        let presets = cx.new(|cx| PresetsCard::new(controls.clone(), cx));
        let units = cx.new(|cx| UnitsCard::new(controls.clone(), cx));
        let checks = cx.new(|cx| ChecksCard::new(controls, cx));
        let own_tests = cx.new(|cx| OwnTestsCard::new(controls.clone(), cx));
        let notices = cx.new(|cx| NoticesCard::new(controls.clone(), cx));
        let has_notices = Watch::new(&controls.connection, Feed::Printer, cx, |session| {
            ShownReceivers::of(session).is_some()
        });

        Self {
            notices: Kept::new(notices, cx),
            has_notices,
            users: Kept::new(users, cx),
            themes: Kept::new(themes, cx),
            presets: Kept::new(presets, cx),
            units: Kept::new(units, cx),
            checks: Kept::new(checks, cx),
            own_tests: Kept::new(own_tests, cx),
        }
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let is_wide = window.viewport_size().width >= px(TWO_COLUMNS_FROM);
        let column = || div().flex().flex_col().gap(px(GAP)).min_w_0();

        let Some(cards) = &self.of_the_printer else {
            return column()
                .w_full()
                .child(self.background.clone())
                .child(self.assistant.clone());
        };

        let look_and_checks = column()
            .child(cards.themes.show(window))
            .child(cards.checks.show(window));
        let notices = cards.has_notices.get().then(|| cards.notices.show(window));
        let others = column()
            .child(self.background.clone())
            .children(notices)
            .child(cards.presets.show(window))
            .child(cards.units.show(window))
            .child(self.assistant.clone())
            .child(cards.own_tests.show(window))
            .child(cards.users.show(window));

        div().flex().gap(px(GAP)).map(|page| {
            if is_wide {
                page.items_start()
                    .child(look_and_checks.flex_1())
                    .child(others.flex_1())
            } else {
                page.flex_col()
                    .child(look_and_checks.w_full())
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

fn a_row(name: &str, words: &str, control: impl IntoElement, skin: Skin) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().font_weight(FontWeight::MEDIUM).child(name.to_owned()))
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(skin.muted)
                        .child(words.to_owned()),
                ),
        )
        .child(div().flex_none().child(control))
}
