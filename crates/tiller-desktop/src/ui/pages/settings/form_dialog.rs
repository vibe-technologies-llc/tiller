use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable as _, IntoElement, Render,
    SharedString, Subscription, Task, Window, div, prelude::*, px,
};
use tiller_client::{Action, Session};

use super::units::why_nothing_is_kept;
use crate::{
    connection::{Outcome, Watch},
    ui::{
        controls::Controls,
        parts::{
            button::{Button, Look},
            text_field::{Lettering, TextField, TextFieldEvent},
        },
    },
};

const GAP: f32 = 16.0;

type Take<F> = Box<dyn Fn(&mut F, String)>;

pub struct FieldOf<F> {
    pub label: SharedString,
    pub example: &'static str,
    pub text: String,
    pub lettering: Lettering,
    pub is_masked: bool,
    pub take: Take<F>,
}

pub trait Form: Sized + 'static {
    const BACK: &'static str;
    const SAVE: &'static str;

    fn title(&self) -> &'static str;

    fn fields(&self) -> Vec<FieldOf<Self>>;

    fn enter(&mut self, session: &Session) -> Option<Action>;

    fn draw(dialog: &FormDialog<Self>, cx: &mut Context<FormDialog<Self>>) -> AnyElement;
}

pub struct FormDialog<F: Form> {
    pub controls: Controls,
    pub form: F,
    pub fields: Vec<Entity<TextField>>,
    refused: Watch<Option<SharedString>>,
    saving: Option<Task<()>>,
    _typing: Vec<Subscription>,
}

pub fn open<F: Form>(controls: &Controls, form: F, window: &mut Window, cx: &mut App) {
    let title = form.title();
    let dialog = cx.new(|cx| FormDialog::new(controls.clone(), form, window, cx));
    let first = dialog.read(cx).first(cx);

    controls.overlays.update(cx, |overlays, cx| {
        overlays.open(title, dialog, &first, window, cx);
    });
}

impl<F: Form> FormDialog<F> {
    fn new(controls: Controls, form: F, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut typing = Vec::new();

        let fields = form
            .fields()
            .into_iter()
            .map(|field| {
                let (field, typed) = Self::field(field, window, cx);

                typing.push(typed);
                field
            })
            .collect();

        Self {
            refused: why_nothing_is_kept(&controls, cx),
            controls,
            form,
            fields,
            saving: None,
            _typing: typing,
        }
    }

    fn first(&self, cx: &App) -> FocusHandle {
        self.fields
            .first()
            .map_or_else(|| cx.focus_handle(), |field| field.focus_handle(cx))
    }

    fn field(
        FieldOf {
            label,
            example,
            text,
            lettering,
            is_masked,
            take,
        }: FieldOf<F>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<TextField>, Subscription) {
        let field = cx.new(|cx| {
            let field = TextField::new(label, example, window, cx).lettering(lettering);
            let mut field = if is_masked { field.masked() } else { field };

            field.set_text(text, cx);
            field
        });
        let typed =
            cx.subscribe_in(
                &field,
                window,
                move |dialog, field, event, window, cx| match event {
                    TextFieldEvent::Changed => {
                        take(&mut dialog.form, field.read(cx).text().to_owned());
                        cx.notify();
                    }

                    TextFieldEvent::Submitted => dialog.save(window, cx),
                    TextFieldEvent::Left => {}
                },
            );

        (field, typed)
    }

    pub fn problem(
        &self,
        tell: impl FnOnce(&F, &Session) -> Option<String>,
        cx: &App,
    ) -> Option<String> {
        let connection = self.controls.connection.read(cx);

        connection.read(|session| tell(&self.form, session))
    }

    pub fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving.is_some() || self.refused.get().is_some() {
            return;
        }

        cx.notify();

        let connection = self.controls.connection.clone();
        let entered = connection.read(cx).read(|session| self.form.enter(session));
        let Some(action) = entered else {
            return;
        };
        let answer = connection.update(cx, |connection, cx| connection.press(&action, cx));
        let Some(answer) = answer else {
            return;
        };

        self.saving = Some(cx.spawn_in(window, async move |this, cx| {
            let is_kept = answer.recv().await == Ok(Outcome::Done);

            let _the_dialog_may_be_gone = this.update_in(cx, |dialog, window, cx| {
                dialog.saving = None;
                cx.notify();

                if is_kept {
                    dialog.close(window, cx);
                }
            });
        }));
    }

    fn close(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.controls
            .overlays
            .update(cx, |overlays, cx| overlays.close(window, cx));
    }
}

impl<F: Form> Render for FormDialog<F> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (saved, closed) = (cx.entity(), cx.entity());

        let back = Button::new("back", F::BACK)
            .on_press(move |window, cx| closed.update(cx, |dialog, cx| dialog.close(window, cx)));
        let save = Button::new("save", F::SAVE)
            .look(Look::Primary)
            .refused(self.refused.get().clone())
            .busy(self.saving.is_some())
            .on_press(move |window, cx| saved.update(cx, |dialog, cx| dialog.save(window, cx)));

        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(F::draw(self, cx))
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
