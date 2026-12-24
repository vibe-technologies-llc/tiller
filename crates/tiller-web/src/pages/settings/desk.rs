use leptos::prelude::*;
use tiller_client::{Action, Session};

use crate::{
    link::{Link, Outcome, Sent},
    parts::button::{Button, Look},
};

pub struct FormDesk<F: 'static> {
    pub link: Link,
    pub form: RwSignal<Option<F>>,
    sent: RwSignal<Option<Sent>>,
    outcome: Memo<Outcome>,
}

impl<F> Clone for FormDesk<F> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<F> Copy for FormDesk<F> {}

impl<F: Send + Sync + 'static> FormDesk<F> {
    pub fn new(link: Link) -> Self {
        let sent = RwSignal::new(None);

        Self {
            link,
            form: RwSignal::new(None),
            sent,
            outcome: link.outcome(sent.into()),
        }
    }

    pub fn open(self, form: impl FnOnce(&Session) -> F) {
        self.sent.set(None);
        self.form.set(Some(self.link.read(form)));
    }

    pub fn close(self) {
        self.form.set(None);
    }

    pub fn change(self, change: impl FnOnce(&mut F)) {
        self.form.update(|form| {
            if let Some(form) = form {
                change(form);
            }
        });
    }

    pub fn save(self, enter: impl FnOnce(&mut F, &Session) -> Option<Action>) {
        if self.outcome.get_untracked() == Outcome::Waiting {
            return;
        }

        let action = self
            .form
            .try_update(|form| self.link.read(|session| enter(form.as_mut()?, session)))
            .flatten();

        if let Some(action) = action {
            self.sent.set(self.link.press(&action));
        }
    }

    pub fn close_once_kept(self) {
        if self.outcome.get() == Outcome::Done && self.form.with_untracked(Option::is_some) {
            self.close();
        }
    }

    pub fn is_open(self) -> Memo<bool> {
        Memo::new(move |_| self.form.read().is_some())
    }

    pub fn read<T>(self, look: impl Fn(&F) -> T + Send + Sync + 'static) -> Memo<T>
    where
        T: Default + PartialEq + Send + Sync + 'static,
    {
        Memo::new(move |_| self.form.read().as_ref().map_or_default(&look))
    }

    pub fn problem(self, tell: fn(&F, &Session) -> Option<String>) -> Memo<Option<String>> {
        self.read(move |form| self.link.read(|session| tell(form, session)))
    }
}

#[component]
pub fn FormButtons<F: Send + Sync + 'static>(
    desk: FormDesk<F>,
    back: &'static str,
    save: &'static str,
    enter: fn(&mut F, &Session) -> Option<Action>,
) -> impl IntoView {
    view! {
        <div class="dialog-buttons">
            <Button label=back on_press=move |()| desk.close() />
            <Button
                label=save
                look=Look::Primary
                is_busy=move || desk.outcome.get() == Outcome::Waiting
                on_press=move |()| desk.save(enter)
            />
        </div>
    }
}
