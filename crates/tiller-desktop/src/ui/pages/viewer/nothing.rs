use std::rc::Rc;

use gpui::{App, IntoElement, div, prelude::*, px};
use tiller_client::{FilePath, ViewerBlank, ViewerOffer};

use crate::ui::{
    fonts::EvenFigures as _,
    parts::{
        button::{Button, Look},
        empty::Empty,
        icon::Icon,
        progress::Progress,
    },
    skin::Skin,
};

const WIDTH: f32 = 320.0;

pub type OnLoad = Rc<dyn Fn(&FilePath, &mut App)>;

pub fn nothing_open(
    blank: &ViewerBlank,
    on_load: &OnLoad,
    on_call_off: impl Fn(&mut App) + 'static,
    skin: Skin,
) -> Empty {
    let reading = blank.transfer.as_ref().map(|transfer| {
        let fraction = transfer.fraction.unwrap_or_default();

        div()
            .debug_selector(|| "reading a file".to_owned())
            .flex()
            .flex_col()
            .items_center()
            .gap(px(12.0))
            .w(px(WIDTH))
            .child(Progress::new(ViewerBlank::READING, fraction, transfer.tone))
            .child(
                div()
                    .even_figures()
                    .text_color(skin.muted)
                    .child(transfer.words.clone()),
            )
            .child(
                Button::new("stop-reading", ViewerBlank::STOP_READING)
                    .icon(Icon::Close)
                    .on_press(move |_, cx| on_call_off(cx)),
            )
    });
    let offer = blank
        .offer
        .iter()
        .map(|offer| offered(offer, on_load, Look::Primary));

    Empty::new(Icon::Viewer, blank.title.clone(), blank.words.clone())
        .children(reading)
        .children(offer)
}

pub fn offered(offer: &ViewerOffer, on_load: &OnLoad, look: Look) -> impl IntoElement + use<> {
    let (path, on_load) = (offer.path.clone(), Rc::clone(on_load));

    Button::new(offer.label.clone(), offer.label.clone())
        .look(look)
        .refused(offer.refused.clone())
        .on_press(move |_, cx| on_load(&path, cx))
}
