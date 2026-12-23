use leptos::prelude::*;
use tiller_client::{PriceForm, Session};

use crate::{
    link::{Feed, Link, Outcome, Sent, expect_link},
    parts::{
        button::{Button, Look},
        choice::Choice,
        dialog::Dialog,
        text_field::TextField,
    },
};

#[derive(Clone, Copy)]
pub struct PriceDesk {
    link: Link,
    pub form: RwSignal<Option<PriceForm>>,
    sent: RwSignal<Vec<Sent>>,
    outcome: Memo<Outcome>,
}

impl PriceDesk {
    pub fn new(link: Link) -> Self {
        let sent = RwSignal::new(Vec::<Sent>::new());

        Self {
            link,
            form: RwSignal::new(None),
            sent,
            outcome: link.follow(Feed::Answers, move |_| outcome_of(&sent.read())),
        }
    }

    pub fn open(self) {
        self.sent.set(Vec::new());
        self.form.set(Some(self.link.read(PriceForm::of)));
    }

    pub fn close(self) {
        self.form.set(None);
    }

    pub fn change(self, change: impl FnOnce(&mut PriceForm)) {
        self.form.update(|form| {
            if let Some(form) = form {
                change(form);
            }
        });
    }

    pub fn save(self) {
        if self.outcome.get_untracked() == Outcome::Waiting {
            return;
        }

        let Some(changes) = self
            .form
            .try_update(|form| form.as_mut()?.enter())
            .flatten()
        else {
            return;
        };

        if changes.is_empty() {
            self.close();
            return;
        }

        let sent: Option<Vec<_>> = changes
            .iter()
            .map(|change| self.link.change_prices(change))
            .collect();

        self.sent.set(sent.unwrap_or_default());
    }

    pub fn close_once_kept(self) {
        if self.outcome.get() == Outcome::Done {
            self.close();
        }
    }

    fn read<T>(self, look: impl Fn(&PriceForm) -> T + Send + Sync + 'static) -> Memo<T>
    where
        T: Default + PartialEq + Send + Sync + 'static,
    {
        Memo::new(move |_| self.form.read().as_ref().map_or_default(&look))
    }
}

fn outcome_of(sent: &[Sent]) -> Outcome {
    if sent.is_empty() {
        Outcome::Nothing
    } else if sent.iter().any(Sent::is_waiting) {
        Outcome::Waiting
    } else if sent
        .iter()
        .all(|ticket| matches!(ticket.outcome(), Some(Ok(_))))
    {
        Outcome::Done
    } else {
        Outcome::Refused
    }
}

#[component]
pub fn PricesButton(#[prop(into)] refused: Signal<Option<String>>) -> impl IntoView {
    let desk = PriceDesk::new(expect_link());
    let is_open = Memo::new(move |_| desk.form.read().is_some());

    Effect::new(move |_| desk.close_once_kept());

    view! {
        <Button
            label=PriceForm::OPEN
            look=Look::Bare
            refused
            on_press=move |()| desk.open()
        />
        <Show when=move || is_open.get()>
            <Dialog title=PriceForm::TITLE on_close=move |()| desk.close()>
                <Fields desk />
            </Dialog>
        </Show>
    }
}

#[component]
fn Fields(desk: PriceDesk) -> impl IntoView {
    let refused = desk.link.follow(Feed::Printer, |session: &Session| {
        session
            .refuses_new_prices()
            .map(|reason| reason.to_string())
    });
    let styles = desk.read(PriceForm::styles);
    let materials = desk.form.with_untracked(|form| {
        form.as_ref()
            .map_or_default(|form| form.materials().map(str::to_owned).collect::<Vec<_>>())
    });

    let written = move || {
        let names = styles.get();

        (!names.is_empty()).then(|| {
            view! {
                <Choice
                    label=PriceForm::WRITTEN
                    names
                    chosen=desk.read(PriceForm::style)
                    on_choose=move |index| desk.change(|form| form.choose_style(index))
                    is_segmented=true
                />
            }
        })
    };
    let prices = materials
        .into_iter()
        .enumerate()
        .map(|(index, material)| {
            view! {
                <TextField
                    label=material
                    placeholder=PriceForm::NO_PRICE
                    value=desk.read(move |form| form.price(index).to_owned())
                    problem=desk.read(move |form| form.price_problem(index))
                    on_type=move |text| desk.change(|form| form.type_price(index, text))
                    on_enter=move |()| desk.save()
                    is_number=true
                />
            }
        })
        .collect_view();

    view! {
        <p>{PriceForm::ABOUT}</p>
        <TextField
            label=PriceForm::SIGN
            placeholder=PriceForm::SIGN_EXAMPLE
            value=desk.read(|form| form.sign().to_owned())
            problem=desk.read(PriceForm::sign_problem)
            on_type=move |text| desk.change(|form| form.type_sign(text))
            on_enter=move |()| desk.save()
        />
        {written}
        <fieldset class="prices">
            <legend>{PriceForm::PER_KILOGRAM}</legend>
            {prices}
        </fieldset>
        <div class="dialog-buttons">
            <Button label=PriceForm::BACK on_press=move |()| desk.close() />
            <Button
                label=PriceForm::SAVE
                look=Look::Primary
                refused
                is_busy=move || desk.outcome.get() == Outcome::Waiting
                on_press=move |()| desk.save()
            />
        </div>
    }
}
