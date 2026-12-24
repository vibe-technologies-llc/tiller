use gpui::{App, Entity, prelude::*};
use tiller_client::{FileDeed, FilePath, Page};

use super::viewing::Viewing;
use crate::{
    desk::Desk,
    ui::{controls::Controls, parts::button::Button},
};

#[derive(Clone)]
pub struct ViewerDesk {
    viewing: Entity<Viewing>,
    desk: Entity<Desk>,
}

impl ViewerDesk {
    pub fn new(controls: &Controls, desk: &Entity<Desk>, cx: &mut App) -> Self {
        Self {
            viewing: cx.new(|cx| Viewing::new(&controls.connection, cx)),
            desk: desk.clone(),
        }
    }

    pub fn viewing(&self) -> &Entity<Viewing> {
        &self.viewing
    }

    pub fn view(&self, path: FilePath, cx: &mut App) {
        self.viewing
            .update(cx, |viewing, cx| viewing.show(path, cx));
        self.desk
            .update(cx, |desk, cx| desk.open_page(Page::Viewer, cx));
    }

    pub fn button(&self, path: FilePath) -> Button {
        let desk = self.clone();

        Button::new("view", FileDeed::View.label())
            .icon(FileDeed::View.icon())
            .on_press(move |_, cx| desk.view(path.clone(), cx))
    }
}
