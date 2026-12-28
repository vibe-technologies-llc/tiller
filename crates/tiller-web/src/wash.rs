#[cfg(test)]
mod tests;

use leptos::prelude::*;
use tiller_client::Session;
use tiller_theme::{Channels, Colour, Wash, main_colour};
use web_sys::HtmlImageElement;

use crate::{
    appearance::Appearance,
    browser::pixels_of,
    link::{Feed, Link, expect_link},
    parts::picture::Picture,
    routes::Route,
};

const ANY_PICTURE: u32 = 1;

#[derive(Clone, Copy)]
pub struct PrintColour {
    seen: RwSignal<Option<Seen>>,
}

#[derive(Clone, PartialEq)]
struct Seen {
    file: String,
    colour: Option<Colour>,
}

impl PrintColour {
    pub fn new() -> Self {
        Self {
            seen: RwSignal::new(None),
        }
    }

    pub fn saw(self, file: String, colour: Option<Colour>) {
        let seen = Some(Seen { file, colour });

        if self.seen.with_untracked(|last| *last != seen) {
            self.seen.set(seen);
        }
    }

    pub fn follow(
        self,
        link: Link,
        appearance: Appearance,
        route: Signal<Route>,
    ) -> Signal<String> {
        let printed = link.follow(Feed::Printer, printed_file);
        let tint = Memo::new(move |_| {
            let file = printed.get()?;

            self.seen.with(|seen| {
                seen.as_ref()
                    .filter(|seen| seen.file == file)
                    .and_then(|seen| seen.colour)
            })
        });

        Signal::derive(move || {
            tint.get()
                .filter(|_| route.get() != Route::Printers)
                .map_or_default(|tint| {
                    let wash = Wash::under_links(&appearance.theme().palette).of(tint);

                    format!("--wash:{wash};")
                })
        })
    }
}

fn printed_file(session: &Session) -> Option<String> {
    let printer = session.known().printer;

    printer.picture(ANY_PICTURE)?;
    Some(printer.job().file.clone())
}

#[component]
pub fn PrintPicture(#[prop(into)] path: Signal<Option<String>>) -> impl IntoView {
    let link = expect_link();
    let colour = expect_context::<PrintColour>();

    let read_its_colour = Callback::new(move |picture: HtmlImageElement| {
        if let Some(file) = link.read(printed_file) {
            let seen = pixels_of(&picture).and_then(|pixels| main_colour(&pixels, Channels::Rgba));

            colour.saw(file, seen);
        }
    });

    view! { <Picture path on_shown=read_its_colour /> }
}
