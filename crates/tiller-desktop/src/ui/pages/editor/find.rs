use gpui::{
    Context, Entity, EventEmitter, FocusHandle, Focusable as _, IntoElement, Render, Role, Window,
    div, prelude::*, px,
};
use tiller_client::{Direction, Editor, Search};

use crate::{
    editing::Editing,
    ui::{
        keys::{self, BESIDE_THE_CODE},
        parts::{
            button::Button,
            icon::Icon,
            text_field::{Lettering, TextField, TextFieldEvent},
            toggle::Toggle,
        },
        skin::Skin,
    },
};

pub struct PutAway;

pub struct FindBar {
    editing: Entity<Editing>,
    words: Entity<TextField>,
}

impl EventEmitter<PutAway> for FindBar {}

impl FindBar {
    pub fn new(editing: &Entity<Editing>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let words = cx.new(|cx| {
            TextField::new(Search::LABEL, Search::LABEL, window, cx).lettering(Lettering::Code)
        });

        cx.observe(editing, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&words, |bar, words, event, cx| match event {
            TextFieldEvent::Changed => {
                let words = words.read(cx).text().to_owned();

                bar.turn(cx, |editor| {
                    let minds_case = editor.search().minds_case();

                    editor.look_for(&words, minds_case);
                });
            }

            TextFieldEvent::Submitted => bar.go(Direction::Forward, cx),
            TextFieldEvent::Left => {}
        })
        .detach();

        Self {
            editing: editing.clone(),
            words,
        }
    }

    pub fn first(&self, cx: &Context<impl Render>) -> FocusHandle {
        self.words.focus_handle(cx)
    }

    fn turn(&self, cx: &mut Context<Self>, turn: impl FnOnce(&mut Editor)) {
        self.editing
            .update(cx, |editing, cx| editing.turn(cx, turn));
    }

    fn go(&self, direction: Direction, cx: &mut Context<Self>) {
        self.turn(cx, |editor| editor.go_to_a_match(direction));
    }

    pub fn put_away(&mut self, cx: &mut Context<Self>) {
        self.turn(cx, |editor| editor.look_for("", false));
        cx.emit(PutAway);
    }

    fn step(direction: Direction, cx: &Context<Self>) -> Button {
        let (label, icon) = match direction {
            Direction::Backward => (Search::PREVIOUS, Icon::Up),
            Direction::Forward => (Search::NEXT, Icon::Down),
        };
        let bar = cx.entity();

        Button::icon_only(label, label, icon)
            .on_press(move |_, cx| bar.update(cx, |bar, cx| bar.go(direction, cx)))
    }
}

impl Render for FindBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_focused = self.words.focus_handle(cx).is_focused(window);
        let editor = self.editing.read(cx).editor();
        let (found, minds_case) = (editor.search_in_words(), editor.search().minds_case());
        let (minding, putting_away) = (cx.entity(), cx.entity());

        div()
            .id("find")
            .role(Role::Search)
            .key_context(BESIDE_THE_CODE)
            .on_action(cx.listener(|bar, _: &keys::Dismiss, _, cx| bar.put_away(cx)))
            .on_action(cx.listener(|bar, _: &keys::FindPrevious, _, cx| {
                bar.go(Direction::Backward, cx);
            }))
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .min_w(px(140.0))
                    .max_w(px(360.0))
                    .h(px(36.0))
                    .px(px(12.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(if is_focused { skin.accent } else { skin.border })
                    .bg(skin.panel)
                    .child(self.words.clone()),
            )
            .child(
                div()
                    .id("found")
                    .role(Role::Status)
                    .min_w(px(76.0))
                    .text_color(skin.muted)
                    .children(found),
            )
            .child(Self::step(Direction::Backward, cx))
            .child(Self::step(Direction::Forward, cx))
            .child(Toggle::new(
                "minds-case",
                Search::MINDS_CASE,
                minds_case,
                move |is_on, _, cx| {
                    minding.update(cx, |bar, cx| {
                        bar.turn(cx, |editor| {
                            let words = editor.search().words().to_owned();

                            editor.look_for(&words, is_on);
                        });
                    });
                },
            ))
            .child(
                Button::icon_only("put-away", Editor::PUT_AWAY, Icon::Close)
                    .on_press(move |_, cx| putting_away.update(cx, Self::put_away)),
            )
    }
}
