use leptos::prelude::*;
use tiller_client::{Look, ThemeChoice, Topic};
use tiller_theme::Theme;

use crate::{
    browser::{dress_the_page, goes_dark, keep_the_look, look_as_kept},
    link::{Feed, Link},
};

#[derive(Clone, Copy)]
pub struct Appearance {
    pub look: RwSignal<Look>,
    pub is_dark_around: ReadSignal<bool>,
    theme: Memo<Theme>,
    news: Memo<Option<Look>>,
}

impl Appearance {
    pub fn start(link: Link) -> Self {
        let appearance = Self::over(link, look_as_kept(), goes_dark());

        Effect::new(move |_| appearance.take_the_news());
        Effect::new(move |_| dress_the_page(&appearance.theme.read()));
        appearance
    }

    pub fn over(link: Link, look: Look, is_dark_around: ReadSignal<bool>) -> Self {
        let look = RwSignal::new(look);

        let news = link.follow(Feed::Topic(Topic::Settings), move |session| {
            let mut look = look.get();

            look.follow(session.settings()).then_some(look)
        });

        Self {
            look,
            is_dark_around,
            theme: Memo::new(move |_| look.read().theme(is_dark_around.get())),
            news,
        }
    }

    pub fn take_the_news(self) {
        if let Some(news) = self.news.get() {
            self.show(news);
        }
    }

    pub fn css(self) -> String {
        self.theme.read().css_variables()
    }

    pub fn theme(self) -> Theme {
        self.theme.get()
    }

    pub fn choose(self, choice: ThemeChoice) {
        let mut look = self.look.get_untracked();

        look.choose(choice, self.is_dark_around.get_untracked());
        self.show(look);
    }

    pub fn show(self, look: Look) {
        keep_the_look(&look);
        self.look.set(look);
    }
}

#[cfg(test)]
mod tests {
    use tiller_theme::{GLACIER, SNOWFIELD, default_theme};

    const MANIFEST: &str = include_str!("../manifest.webmanifest");
    const PAGE: &str = include_str!("../index.html");
    const OFFLINE: &str = include_str!("../service-worker.js");

    #[test]
    fn an_installed_website_opens_in_the_colours_of_the_usual_theme() {
        let palette = default_theme().palette;
        let manifest: serde_json::Value = serde_json::from_str(MANIFEST).unwrap();

        assert_eq!(manifest["theme_color"], palette.panel.to_string());
        assert_eq!(manifest["background_color"], palette.ground.to_string());
        assert!(PAGE.contains(&format!("content=\"{}\"", palette.panel)));
    }

    #[test]
    fn the_offline_page_is_dark_and_light_as_the_usual_themes_are() {
        for theme in [GLACIER.theme(), SNOWFIELD.theme()] {
            let palette = theme.palette;

            for (name, colour) in [
                ("ground", palette.ground),
                ("text", palette.text),
                ("muted", palette.muted),
                ("accent", palette.accent),
                ("accent-ink", palette.accent_ink),
            ] {
                assert!(
                    OFFLINE.contains(&format!("--{name}: {colour};")),
                    "{name} of {}",
                    theme.name
                );
            }
        }
    }
}
