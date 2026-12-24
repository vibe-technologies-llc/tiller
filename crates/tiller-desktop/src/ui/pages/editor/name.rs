use gpui::{
    Context, Entity, FocusHandle, Focusable as _, IntoElement, Render, Role, Window, div,
    prelude::*, px,
};
use tiller_client::{Editor, Naming};

use crate::{
    editing::Editing,
    ui::{
        keys::{self, BESIDE_THE_CODE},
        parts::{
            button::{Button, Look},
            icon::Icon,
            labelled::Labelled,
            text_field::{TextField, TextFieldEvent},
        },
    },
};

const WIDEST: f32 = 360.0;
const FROM_THE_LABEL_TO_THE_FIELD: f32 = 25.0;

pub struct NameBar {
    editing: Entity<Editing>,
    name: Entity<TextField>,
}

impl NameBar {
    pub fn new(
        editing: &Entity<Editing>,
        proposed: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = cx.new(|cx| {
            let mut field = TextField::new(Naming::NAME, "", window, cx);

            field.set_text(proposed, cx);
            field
        });

        cx.observe(editing, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&name, |bar, _, event, cx| match event {
            TextFieldEvent::Changed => cx.notify(),
            TextFieldEvent::Submitted => bar.save(cx),
            TextFieldEvent::Left => {}
        })
        .detach();

        Self {
            editing: editing.clone(),
            name,
        }
    }

    pub fn first(&self, cx: &Context<impl Render>) -> FocusHandle {
        self.name.focus_handle(cx)
    }

    pub fn choose_the_name(&mut self, cx: &mut Context<Self>) {
        self.name.update(cx, TextField::choose_all);
    }

    fn problem(&self, cx: &Context<Self>) -> Option<String> {
        let name = self.name.read(cx).text().to_owned();

        self.editing.read(cx).read(cx, |session, editor| {
            editor
                .problem_with_the_name(&name, session)
                .map(|reason| reason.to_string())
        })
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let name = self.name.read(cx).text().to_owned();

        self.editing.update(cx, |editing, cx| {
            editing.save_as(&name, cx);
        });
    }

    fn put_away(&mut self, cx: &mut Context<Self>) {
        self.editing.update(cx, |editing, cx| {
            editing.turn(cx, Editor::call_off_naming);
        });
    }
}

impl Render for NameBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let problem = self.problem(cx);
        let (saving, putting_away) = (cx.entity(), cx.entity());

        div()
            .id("name")
            .debug_selector(|| "name of the file".to_owned())
            .role(Role::Group)
            .aria_label(Naming::TITLE)
            .key_context(BESIDE_THE_CODE)
            .on_action(cx.listener(|bar, _: &keys::Dismiss, _, cx| bar.put_away(cx)))
            .flex()
            .flex_none()
            .items_start()
            .gap(px(8.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .max_w(px(WIDEST))
                    .child(Labelled::new(Naming::NAME, &self.name).problem(problem.clone())),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(px(8.0))
                    .pt(px(FROM_THE_LABEL_TO_THE_FIELD))
                    .child(
                        Button::new("save-under", Naming::SAVE)
                            .look(Look::Primary)
                            .refused(problem)
                            .on_press(move |_, cx| saving.update(cx, Self::save)),
                    )
                    .child(
                        Button::icon_only("put-the-name-away", Editor::PUT_AWAY, Icon::Close)
                            .on_press(move |_, cx| putting_away.update(cx, Self::put_away)),
                    ),
            )
    }
}
