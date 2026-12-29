mod about;
mod browser;
mod check;
mod deeds;
mod forms;
mod line;
mod list;
mod sending;

use gpui::{
    App, Context, Entity, IntoElement, Pixels, Point, Render, ScrollHandle, Subscription, Window,
    div, prelude::*, px,
};
use tiller_client::FilePath;

#[cfg(test)]
pub use self::list::FileList;
use self::{about::About, browser::Browser, deeds::Deeds};
pub use self::{
    check::check_shown,
    deeds::press,
    line::{columns_that_fit, file_line, picture_of},
    list::{Dragged, judge},
    sending::{Sending, transfer_line},
};
use crate::{
    desk::Desk,
    ui::{controls::Controls, pages::viewer::ViewerDesk, pressed::spend_the_key_down},
};

pub const ROOM_FOR_WHAT_IS_SENT: f32 = 240.0;

#[derive(Clone)]
pub struct FilesDesk {
    place: Entity<Place>,
    sending: Entity<Sending>,
    viewer: ViewerDesk,
}

#[derive(Default)]
pub struct Place {
    pub open: FilePath,
}

pub struct Opened(pub FilePath);

pub struct Files {
    controls: Controls,
    desk: Entity<Desk>,
    place: Entity<Place>,
    sending: Entity<Sending>,
    viewer: ViewerDesk,
    scroll: ScrollHandle,
    browser: Entity<Browser>,
    about: Option<Entity<About>>,
    left_at: Point<Pixels>,
    _following: [Subscription; 2],
}

impl FilesDesk {
    pub fn new(controls: &Controls, desk: &Entity<Desk>, window: &Window, cx: &mut App) -> Self {
        Self {
            place: cx.new(|_| Place::default()),
            sending: cx.new(|cx| Sending::new(controls, window, cx)),
            viewer: ViewerDesk::new(controls, desk, cx),
        }
    }

    pub fn fetch(&self, path: FilePath, cx: &mut App) {
        self.sending.update(cx, |_, cx| Sending::fetch(path, cx));
    }

    pub fn open_at(&self, folder: FilePath, cx: &mut App) {
        self.place.update(cx, |place, _| place.open = folder);
    }

    pub fn open_folder(&self, cx: &App) -> FilePath {
        self.place.read(cx).open.clone()
    }

    pub fn viewer(&self) -> &ViewerDesk {
        &self.viewer
    }

    pub fn sending(&self) -> &Entity<Sending> {
        &self.sending
    }
}

impl Files {
    pub fn new(
        controls: &Controls,
        desk: &Entity<Desk>,
        files_desk: &FilesDesk,
        scroll: ScrollHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let FilesDesk {
            sending, viewer, ..
        } = files_desk;

        let browser =
            cx.new(|cx| Browser::new(controls, desk, files_desk, scroll.clone(), window, cx));

        Self {
            _following: [
                cx.subscribe_in(&browser, window, |files, _, Opened(path), window, cx| {
                    files.left_at = files.scroll.offset();
                    files.open(path.clone(), window, cx);
                }),
                cx.observe(sending, |_, _, cx| cx.notify()),
            ],
            controls: controls.clone(),
            desk: desk.clone(),
            place: files_desk.place.clone(),
            sending: sending.clone(),
            viewer: viewer.clone(),
            scroll,
            browser,
            about: None,
            left_at: Point::default(),
        }
    }

    #[cfg(test)]
    pub fn list(&self, cx: &App) -> Entity<FileList> {
        self.browser.read(cx).list().clone()
    }

    pub fn shown_file(&self, cx: &App) -> Option<FilePath> {
        self.about
            .as_ref()
            .map(|about| about.read(cx).path().clone())
    }

    pub fn show_the_file(&mut self, path: FilePath, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(folder) = path.parent() {
            self.place.update(cx, |place, cx| {
                place.open = folder;
                cx.notify();
            });
        }

        if self.about.is_none() {
            self.left_at = self.scroll.offset();
        }

        self.open(path, window, cx);
    }

    pub fn back_to_the_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.about.is_some() {
            self.go_back(window, cx);
        }
    }

    fn open(&mut self, path: FilePath, window: &mut Window, cx: &mut Context<Self>) {
        let files = cx.weak_entity();
        let deeds = Deeds {
            controls: self.controls.clone(),
            desk: self.desk.clone(),
            sending: self.sending.clone(),
            viewer: self.viewer.clone(),
            shows_hidden: self.desk.read(cx).files_layout().shows_hidden,
        };
        let go_on = move |path: Option<FilePath>, window: &mut Window, cx: &mut App| {
            let _the_page_may_be_gone = files.update(cx, |files, cx| match path {
                Some(path) => files.open(path, window, cx),
                None => files.go_back(window, cx),
            });
        };

        self.scroll.set_offset(Point::default());
        self.about = Some(cx.new(|cx| About::new(deeds, path, go_on, window, cx)));
        cx.notify();
    }

    fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.about = None;
        self.scroll.set_offset(self.left_at);
        spend_the_key_down(window, cx);
        self.browser
            .update(cx, |browser, cx| browser.take_the_focus(window, cx));
        cx.notify();
    }
}

impl Render for Files {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_covered = !self.sending.read(cx).is_empty();

        div()
            .map(|page| match &self.about {
                Some(about) => page.child(about.clone()),
                None => page.child(self.browser.clone()),
            })
            .when(is_covered, |page| {
                page.child(div().h(px(ROOM_FOR_WHAT_IS_SENT)))
            })
    }
}
