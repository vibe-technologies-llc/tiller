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
        let button = Button::new("view", FileDeed::View.label()).icon(FileDeed::View.icon());

        self.pressed(button, path)
    }

    pub fn small_button(&self, path: FilePath) -> Button {
        let button = Button::icon_only("view", FileDeed::View.label(), FileDeed::View.icon());

        self.pressed(button, path)
    }

    fn pressed(&self, button: Button, path: FilePath) -> Button {
        let desk = self.clone();

        button.on_press(move |_, cx| desk.view(path.clone(), cx))
    }
}
