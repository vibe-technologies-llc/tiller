use gpui::{
    App, Context, Entity, Focusable as _, IntoElement, Render, Subscription, Task, Window, div,
    prelude::*, px,
};
use tiller_client::{ReceiverForm, ReceiverText};

use super::{super::quiet, code};
use crate::{
    connection::{Answer, Outcome},
    ui::{
        controls::Controls,
        parts::{
            button::{Button, Look},
            choice::Choice,
            labelled::{Labelled, named_above},
            switch::Switch,
            text_field::{TextField, TextFieldEvent},
            tick::Tick,
        },
        skin::Skin,
    },
};

const GAP: f32 = 12.0;

struct Field {
    which: ReceiverText,
    input: Entity<TextField>,
    _typing: Subscription,
}

struct ReceiverDialog {
    controls: Controls,
    form: ReceiverForm,
    fields: Vec<Field>,
    saving: Option<Task<()>>,
}

pub fn open(controls: &Controls, form: ReceiverForm, window: &mut Window, cx: &mut App) {
    let title = form.title();
    let dialog = cx.new(|cx| ReceiverDialog::new(controls.clone(), form, window, cx));
    let first = dialog.read(cx).first(cx);

    controls.overlays.update(cx, |overlays, cx| {
        overlays.open(title, dialog, &first, window, cx);
    });
}

impl ReceiverDialog {
    fn new(
        controls: Controls,
        form: ReceiverForm,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut dialog = Self {
            controls,
            form,
            fields: Vec::new(),
            saving: None,
        };

        dialog.make_the_fields(window, cx);
        dialog
    }

    fn make_the_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let texts = [ReceiverText::Name]
            .into_iter()
            .chain(self.form.service_texts())
            .chain([
                ReceiverText::Shares,
                ReceiverText::From,
                ReceiverText::Until,
                ReceiverText::Opens,
            ]);

        self.fields = texts
            .map(|which| self.make_a_field(which, window, cx))
            .collect();
    }

    fn make_a_field(
        &self,
        which: ReceiverText,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Field {
        let field = self.form.field(which);
        let text = self.form.text(which).to_owned();

        let input = cx.new(|cx| {
            let input = TextField::new(field.label, field.example, window, cx);
            let mut input = if field.is_secret {
                input.masked()
            } else {
                input
            };

            input.set_text(text, cx);
            input
        });
        let typing =
            cx.subscribe_in(
                &input,
                window,
                move |dialog, input, event, window, cx| match event {
                    TextFieldEvent::Changed => {
                        let text = input.read(cx).text().to_owned();

                        dialog.form.type_text(which, text);
                        cx.notify();
                    }

                    TextFieldEvent::Submitted => dialog.save(window, cx),
                    TextFieldEvent::Left => {}
                },
            );

        Field {
            which,
            input,
            _typing: typing,
        }
    }

    fn first(&self, cx: &App) -> gpui::FocusHandle {
        self.fields
            .first()
            .map_or_else(|| cx.focus_handle(), |field| field.input.focus_handle(cx))
    }

    fn labelled(&self, which: ReceiverText) -> Option<impl IntoElement + use<>> {
        let field = self.fields.iter().find(|field| field.which == which)?;
        let shown = self.form.field(which);

        let labelled = Labelled::new(shown.label, &field.input).problem(self.form.problem(which));

        Some(match shown.help {
            Some(help) => labelled.help(help),
            None => labelled,
        })
    }

    fn services(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let names = self.form.services()?;
        let dialog = cx.entity();

        let choice = Choice::new(
            "service",
            ReceiverForm::SERVICE,
            names,
            self.form.service(),
            move |index, window, cx| {
                dialog.update(cx, |dialog, cx| {
                    dialog.form.choose_service(index);
                    dialog.make_the_fields(window, cx);
                    cx.notify();
                });
            },
        )
        .in_a_grid();

        Some(named_above(ReceiverForm::SERVICE, choice, Skin::of(cx)))
    }

    fn events(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ticks = self
            .form
            .events()
            .into_iter()
            .enumerate()
            .map(|(index, (name, is_on))| {
                let dialog = cx.entity();

                Tick::new(("event", index), name, is_on, move |is_on, _, cx| {
                    dialog.update(cx, |dialog, cx| {
                        dialog.form.tick_event(index, is_on);
                        cx.notify();
                    });
                })
            });

        named_above(
            ReceiverForm::EVENTS,
            div().flex().flex_col().children(ticks),
            Skin::of(cx),
        )
    }

    fn quiet_time(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let dialog = cx.entity();
        let is_quiet = self.form.is_quiet();

        let switch = Switch::new(
            "quiet",
            ReceiverForm::QUIET,
            is_quiet,
            move |is_on, _, cx| {
                dialog.update(cx, |dialog, cx| {
                    dialog.form.set_quiet(is_on);
                    cx.notify();
                });
            },
        );
        let times = is_quiet.then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(GAP))
                .children(self.labelled(ReceiverText::From))
                .children(self.labelled(ReceiverText::Until))
                .child(quiet(ReceiverForm::QUIET_HELP, Skin::of(cx)))
        });

        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(switch)
            .children(times)
    }

    fn pictures(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let dialog = cx.entity();
        let skin = Skin::of(cx);

        let choice = Choice::new(
            "picture",
            ReceiverForm::PICTURE,
            ReceiverForm::pictures(),
            self.form.picture(),
            move |index, _, cx| {
                dialog.update(cx, |dialog, cx| {
                    dialog.form.choose_picture(index);
                    cx.notify();
                });
            },
        )
        .in_a_grid();

        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(named_above(ReceiverForm::PICTURE, choice, skin))
            .child(quiet(ReceiverForm::PICTURE_HELP, skin))
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving.is_some() {
            return;
        }

        cx.notify();

        let connection = self.controls.connection.clone();
        let entered = connection.read(cx).read(|session| self.form.enter(session));
        let Some(action) = entered else {
            return;
        };

        let answer = connection.update(cx, |connection, cx| connection.press(&action, cx));

        self.saving = answer.map(|answer| Self::once_answered(answer, window, cx));
    }

    fn once_answered(answer: Answer, window: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn_in(window, async move |this, cx| {
            let is_kept = answer.recv().await == Ok(Outcome::Done);

            let _the_dialog_may_be_gone = this.update_in(cx, |dialog, window, cx| {
                dialog.saving = None;
                cx.notify();

                if is_kept && !code::open_if_there(&dialog.controls, window, cx) {
                    dialog
                        .controls
                        .overlays
                        .update(cx, |overlays, cx| overlays.close(window, cx));
                }
            });
        })
    }
}

impl Render for ReceiverDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let overlays = self.controls.overlays.clone();
        let saved = cx.entity();

        let back = Button::new("back", ReceiverForm::BACK).on_press(move |window, cx| {
            overlays.update(cx, |overlays, cx| overlays.close(window, cx));
        });
        let save = Button::new("save", self.form.save_words())
            .look(Look::Primary)
            .busy(self.saving.is_some())
            .on_press(move |window, cx| saved.update(cx, |dialog, cx| dialog.save(window, cx)));

        let texts: Vec<_> = [ReceiverText::Name]
            .into_iter()
            .chain(self.form.service_texts())
            .filter_map(|which| self.labelled(which))
            .collect();
        let shares = self
            .form
            .tells_shares()
            .then(|| self.labelled(ReceiverText::Shares))
            .flatten();

        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .children(self.services(cx))
            .children(texts)
            .child(self.events(cx))
            .children(shares)
            .child(self.quiet_time(cx))
            .child(self.pictures(cx))
            .children(self.labelled(ReceiverText::Opens))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.0))
                    .child(back)
                    .child(save),
            )
    }
}
