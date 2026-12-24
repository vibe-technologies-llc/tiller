use gpui::{IntoElement as _, ParentElement as _};
use tiller_client::{Film, TimelapseHead};

use crate::ui::{
    pages::{film_card, head_face},
    parts::{button::Button, card::Card, picture::Picture},
    skin::Skin,
};

pub fn timelapse(skin: Skin) -> Card {
    let heads = TimelapseHead::examples().into_iter().map(|head| {
        let deeds = head
            .deeds
            .iter()
            .map(|deed| Button::new("deed", deed.label.clone()).into_any_element())
            .collect();

        head_face(&head, Picture::nothing_yet(skin), deeds, skin)
    });
    let films = Film::examples().into_iter().map(|film| {
        film_card(
            &film,
            Picture::nothing_yet(skin),
            None,
            |_, _| {},
            |_, _| {},
            skin,
        )
    });

    Card::new("Time-lapse").children(heads).children(films)
}
