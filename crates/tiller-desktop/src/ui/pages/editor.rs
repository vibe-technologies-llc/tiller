mod code;
mod find;
mod input;
mod lines;
mod name;
mod painted;
mod paper;
mod pointer;
mod side;

use gpui::{
    App, Context, Entity, IntoElement, Render, Role, WeakEntity, Window, div, prelude::*, px,
};
use tiller_client::{Page, Question, Subject, WayBack};

pub use self::paper::{Paper, no_text, saving_line};
use crate::{
    desk::Desk,
    editing::Editing,
    ui::{
        asking::{Asked, ask},
        controls::Controls,
        pages::files::FilesDesk,
        parts::button::{Button, Look},
    },
};

const WIDE: f32 = 1200.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    OfTheWindow,
    Narrow,
}

pub struct EditorPage {
    editing: Entity<Editing>,
    desk: Entity<Desk>,
    files_desk: FilesDesk,
    controls: Controls,
    paper: Entity<Paper>,
    was_open: bool,
    asked: Option<(Question, WeakEntity<Asked>)>,
}

impl Room {
    fn is_wide(self, window: &Window) -> bool {
        self == Self::OfTheWindow && window.viewport_size().width >= px(WIDE)
    }
}

impl EditorPage {
    pub fn new(
        editing: &Entity<Editing>,
        desk: &Entity<Desk>,
        files_desk: &FilesDesk,
        controls: &Controls,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let with = Some(controls.clone());
        let paper = cx.new(|cx| Paper::new(editing, Room::OfTheWindow, with, window, cx));

        cx.observe_in(editing, window, |page, _, window, cx| {
            page.follow(window, cx);
        })
        .detach();
        cx.observe_in(&controls.overlays, window, |page, _, window, cx| {
            page.follow(window, cx);
        })
        .detach();

        let mut page = Self {
            editing: editing.clone(),
            desk: desk.clone(),
            files_desk: files_desk.clone(),
            controls: controls.clone(),
            paper,
            was_open: false,
            asked: None,
        };

        page.follow(window, cx);
        page
    }

    #[cfg(test)]
    pub fn paper(&self) -> &Entity<Paper> {
        &self.paper
    }

    #[cfg(test)]
    pub fn editing(&self) -> &Entity<Editing> {
        &self.editing
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let editor = self.editing.read(cx).editor();
        let (is_open, question) = (editor.is_open(), editor.question());

        if is_open && !self.was_open && !self.controls.overlays.read(cx).is_open() {
            self.go_back_to_the_text(window, cx);
        }

        self.was_open = is_open;
        self.put(question, window, cx);
    }

    fn go_back_to_the_text(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.paper
            .update(cx, |paper, cx| paper.take_the_focus(window, cx));
    }

    fn put(&mut self, question: Option<Question>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((asked, dialog)) = self.asked.take() {
            let dialog = dialog.upgrade();

            if let Some(dialog) = &dialog
                && question.as_ref() != Some(&asked)
            {
                dialog.update(cx, |dialog, cx| dialog.take_back(window, cx));
            } else if let Some(dialog) = dialog {
                self.asked = Some((asked, dialog.downgrade()));
                return;
            }
        }

        let Some(question) = question.filter(|_| !self.controls.overlays.read(cx).is_open()) else {
            return;
        };

        let (editing, page) = (self.editing.clone(), cx.weak_entity());
        let on_answer = move |is_agreed, window: &mut Window, cx: &mut App| {
            editing.update(cx, |editing, cx| {
                editing.change(cx, |editor, session| editor.answer(is_agreed, session));
            });

            let _the_page_may_be_gone = page.update(cx, |page, cx| {
                page.go_back_to_the_text(window, cx);
            });
        };

        let dialog = ask(
            question.clone(),
            &self.controls.overlays,
            on_answer,
            window,
            cx,
        );

        self.asked = Some((question, dialog));
    }

    fn go_back(&self, cx: &mut Context<Self>) {
        let subject = self.editing.read(cx).editor().subject();
        let Some(way_back) = subject.map(Subject::way_back) else {
            return;
        };

        let page = match way_back {
            WayBack::Page(page) => page,

            WayBack::Folder(folder) => {
                self.files_desk.open_at(folder, cx);
                Page::Files
            }
        };

        self.desk.update(cx, |desk, cx| desk.open_page(page, cx));
    }
}

impl Render for EditorPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editor = self.editing.read(cx).editor();
        let title = editor.title().to_owned();
        let way_back = editor.subject().map(|subject| subject.way_back().label());
        let page = cx.entity();

        div()
            .flex()
            .flex_1()
            .flex_col()
            .gap(px(12.0))
            .min_h_0()
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .flex_wrap()
                    .items_center()
                    .gap_x(px(8.0))
                    .children(way_back.map(|label| {
                        Button::new("back", label)
                            .look(Look::Bare)
                            .on_press(move |_, cx| page.update(cx, |page, cx| page.go_back(cx)))
                    }))
                    .child(
                        div()
                            .id("title")
                            .role(Role::Heading)
                            .aria_label(title.clone())
                            .min_w_0()
                            .child(super::title(title)),
                    ),
            )
            .child(self.paper.clone())
    }
}
