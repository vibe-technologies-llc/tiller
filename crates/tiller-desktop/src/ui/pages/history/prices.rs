use gpui::{
    App, Context, Entity, Focusable as _, IntoElement, Render, Role, SharedString, Subscription,
    Task, Window, div, prelude::*, px, relative,
};
use tiller_client::PriceForm;

use crate::{
    connection::{Feed, Outcome, Watch},
    ui::{
        controls::Controls,
        parts::{
            button::{Button, Look},
            choice::Choice,
            labelled::Labelled,
            text_field::{Lettering, TextField, TextFieldEvent},
        },
        skin::Skin,
    },
};

const GAP: f32 = 16.0;

struct PriceDialog {
    controls: Controls,
    form: PriceForm,
    sign: Entity<TextField>,
    prices: Vec<Entity<TextField>>,
    refused: Watch<Option<SharedString>>,
    saving: Option<Task<()>>,
    _typing: Vec<Subscription>,
}

pub fn ask_for_the_prices(controls: &Controls, window: &mut Window, cx: &mut App) {
    let form = controls.connection.read(cx).read(PriceForm::of);
    let dialog = cx.new(|cx| PriceDialog::new(controls.clone(), form, window, cx));
    let first = dialog.read(cx).sign.focus_handle(cx);

    controls.overlays.update(cx, |overlays, cx| {
        overlays.open(PriceForm::TITLE, dialog, &first, window, cx);
    });
}

impl PriceDialog {
    fn new(
        controls: Controls,
        form: PriceForm,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut typing = Vec::new();

        let sign = Self::field(
            (PriceForm::SIGN, PriceForm::SIGN_EXAMPLE, Lettering::Words),
            form.sign(),
            PriceForm::type_sign,
            &mut typing,
            window,
            cx,
        );
        let prices = form
            .materials()
            .enumerate()
            .map(|(index, material)| {
                Self::field(
                    (material, PriceForm::NO_PRICE, Lettering::Figures),
                    form.price(index),
                    move |form, text| form.type_price(index, text),
                    &mut typing,
                    window,
                    cx,
                )
            })
            .collect();

        Self {
            refused: Watch::new(&controls.connection, Feed::Printer, cx, |session| {
                session
                    .refuses_new_prices()
                    .map(|reason| reason.to_string().into())
            }),
            controls,
            form,
            sign,
            prices,
            saving: None,
            _typing: typing,
        }
    }

    fn field(
        (label, example, lettering): (&str, &'static str, Lettering),
        text: &str,
        take: impl Fn(&mut PriceForm, String) + 'static,
        typing: &mut Vec<Subscription>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TextField> {
        let field = cx.new(|cx| {
            let mut field =
                TextField::new(label.to_owned(), example, window, cx).lettering(lettering);

            field.set_text(text.to_owned(), cx);
            field
        });

        typing.push(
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
            ),
        );

        field
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving.is_some() || self.refused.get().is_some() {
            return;
        }

        cx.notify();

        let Some(changes) = self.form.enter() else {
            return;
        };
        let answers: Option<Vec<_>> = self.controls.connection.update(cx, |connection, cx| {
            changes
                .iter()
                .map(|change| connection.change_prices(change, cx))
                .collect()
        });
        let Some(answers) = answers else {
            return;
        };

        self.saving = Some(cx.spawn_in(window, async move |this, cx| {
            let mut is_kept = true;

            for answer in answers {
                is_kept &= answer.recv().await == Ok(Outcome::Done);
            }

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

    fn currency(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let dialog = cx.entity();
        let styles = self.form.styles();

        let written = (!styles.is_empty()).then(|| {
            Choice::new(
                "written",
                PriceForm::WRITTEN,
                styles,
                self.form.style(),
                move |index, _, cx| {
                    dialog.update(cx, |dialog, cx| {
                        dialog.form.choose_style(index);
                        cx.notify();
                    });
                },
            )
            .segmented()
        });

        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(Labelled::new(PriceForm::SIGN, &self.sign).problem(self.form.sign_problem()))
            .children(written.map(|written| div().flex().child(written)))
    }

    fn materials(&self, skin: Skin) -> impl IntoElement + use<> {
        let fields: Vec<_> = self
            .form
            .materials()
            .zip(&self.prices)
            .enumerate()
            .map(|(index, (material, field))| {
                div().w(relative(0.5)).p(px(GAP / 2.0)).child(
                    Labelled::new(material.to_owned(), field)
                        .problem(self.form.price_problem(index)),
                )
            })
            .collect();

        div()
            .id("prices")
            .role(Role::Group)
            .aria_label(PriceForm::PER_KILOGRAM)
            .flex()
            .flex_col()
            .child(div().text_color(skin.text).child(PriceForm::PER_KILOGRAM))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .m(px(-GAP / 2.0))
                    .mt(px(0.0))
                    .children(fields),
            )
    }
}

impl Render for PriceDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let saved = cx.entity();
        let closed = cx.entity();

        let back = Button::new("back", PriceForm::BACK)
            .on_press(move |window, cx| closed.update(cx, |dialog, cx| dialog.close(window, cx)));
        let save = Button::new("save", PriceForm::SAVE)
            .look(Look::Primary)
            .refused(self.refused.get().clone())
            .busy(self.saving.is_some())
            .on_press(move |window, cx| saved.update(cx, |dialog, cx| dialog.save(window, cx)));

        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(div().text_color(skin.muted).child(PriceForm::ABOUT))
            .child(self.currency(cx))
            .child(self.materials(skin))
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
