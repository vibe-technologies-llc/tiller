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
