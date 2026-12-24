mod desk;
mod legend;
mod nothing;
mod open_file;
mod picture;
mod studio;
mod viewing;

use std::rc::Rc;

use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*};
use tiller_client::{FilePath, ViewerBlank};

use self::nothing::OnLoad;
pub use self::{desk::ViewerDesk, nothing::nothing_open, open_file::OpenFile, viewing::Viewing};
use crate::{clock::since_the_epoch, ui::skin::Skin};

pub struct ViewerPage {
    viewing: Entity<Viewing>,
    open: Entity<OpenFile>,
    blank: Option<ViewerBlank>,
    on_load: OnLoad,
}

impl ViewerPage {
    pub fn new(desk: &ViewerDesk, cx: &mut Context<Self>) -> Self {
        let viewing = desk.viewing().clone();
        let loading = viewing.clone();
        let on_load: OnLoad = Rc::new(move |path: &FilePath, cx: &mut gpui::App| {
            loading.update(cx, |viewing, cx| viewing.load(path, cx));
        });

        viewing.update(cx, |viewing, cx| {
            viewing.look_into_the_folder(cx);
            viewing.change(|_| {}, cx);
        });
        cx.observe(&viewing, |page, _, cx| page.look_again(cx))
            .detach();

        let open = cx.new(|cx| OpenFile::new(&viewing, Rc::clone(&on_load), cx));

        let mut page = Self {
            viewing,
            open,
            blank: None,
            on_load,
        };

        page.look_again(cx);
        page
    }

    fn look_again(&mut self, cx: &mut Context<Self>) {
        let viewing = self.viewing.read(cx);
        let blank = viewing.read(cx, |session, viewer| {
            ViewerBlank::of(session, viewer, since_the_epoch())
        });

        if self.blank != blank {
            self.blank = blank;
            cx.notify();
        }
    }

    #[cfg(test)]
    pub fn viewing(&self) -> &Entity<Viewing> {
        &self.viewing
    }

    #[cfg(test)]
    pub fn times_drawn(&self, cx: &gpui::App) -> [usize; 2] {
        let open = self.open.read(cx);

        [open.times_drawn, open.picture().read(cx).times_drawn]
    }

    #[cfg(test)]
    pub fn is_painted(&self, cx: &gpui::App) -> bool {
        self.open.read(cx).picture().read(cx).is_hung()
    }
}

impl Render for ViewerPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let viewing = self.viewing.clone();

        div().map(|page| match &self.blank {
            None => page.child(self.open.clone()),

            Some(blank) => page.child(nothing_open(
                blank,
                &self.on_load,
                move |cx| viewing.update(cx, Viewing::call_off),
                skin,
            )),
        })
    }
}
