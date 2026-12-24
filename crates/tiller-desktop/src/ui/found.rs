use std::rc::Rc;

use gpui::{App, IntoElement, RenderOnce, Role, Window, div, prelude::*, px};
use tiller_client::{Nearby, NearbyPrinter};

use crate::ui::{parts::button::Button, skin::Skin};

type OnPick = Rc<dyn Fn(&str, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Found {
    printers: Vec<FoundPrinter>,
    words: Option<&'static str>,
    on_pick: OnPick,
}

pub struct FoundPrinter {
    pub printer: NearbyPrinter,
    pub is_added: bool,
}

impl Found {
    pub fn new(
        printers: Vec<FoundPrinter>,
        has_looked_a_while: bool,
        on_pick: impl Fn(&str, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            words: Nearby::words(printers.len(), has_looked_a_while),
            printers,
            on_pick: Rc::new(on_pick),
        }
    }
}

impl RenderOnce for Found {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let skin = Skin::of(cx);
        let small = || div().text_size(px(13.0)).line_height(px(19.0));

        let muted = || small().text_color(skin.muted);

        let rows = self.printers.into_iter().enumerate().map(
            |(index, FoundPrinter { printer, is_added })| {
                let NearbyPrinter { name, address } = printer;
                let on_pick = self.on_pick.clone();

                let add = Button::new(("found", index), Nearby::ADD)
                    .spoken(Some(Nearby::add(&name).into()))
                    .refused(is_added.then_some(Nearby::IS_ADDED));

                div()
                    .id(("found-printer", index))
                    .role(Role::ListItem)
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().child(name))
                            .child(muted().truncate().child(address.clone())),
                    )
                    .child(add.on_press(move |window, cx| on_pick(&address, window, cx)))
            },
        );

        div()
            .debug_selector(|| "found".to_owned())
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(muted().child(Nearby::HEADLINE))
            .children(rows)
            .children(self.words.map(|words| small().child(words)))
    }
}
