use std::rc::Rc;

use gpui::{Context, Entity, prelude::*};
use tiller_client::{Viewer, ViewerBlank};

use super::Showcase;
use crate::ui::{
    pages::{OpenFile, Viewing, nothing_open},
    parts::card::Card,
    skin::Skin,
};

pub struct OpenExample {
    name: &'static str,
    open: Entity<OpenFile>,
}

pub fn viewers(cx: &mut Context<Showcase>) -> Vec<OpenExample> {
    Viewer::examples()
        .into_iter()
        .map(|(name, viewer)| {
            let viewing = cx.new(|_| Viewing::an_example(viewer));

            OpenExample {
                name,
                open: cx.new(|cx| OpenFile::new(&viewing, Rc::new(|_, _| {}), cx)),
            }
        })
        .collect()
}

pub fn shown(open: &[OpenExample], skin: Skin) -> Vec<Card> {
    let open = open
        .iter()
        .map(|example| Card::new(example.name).child(example.open.clone()));
    let blanks = ViewerBlank::examples();
    let blanks = blanks.iter().map(|blank| {
        nothing_open(
            blank,
            &(Rc::new(|_: &_, _: &mut _| {}) as Rc<_>),
            |_| {},
            skin,
        )
    });

    open.chain([Card::new("A viewer without a file").children(blanks)])
        .collect()
}
