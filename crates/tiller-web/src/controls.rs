use leptos::prelude::*;
use tiller_client::{Action, Question};

use crate::{
    link::{Feed, Link, Outcome, Press, Sent, expect_link},
    parts::{
        button::{Button, Look},
        dialog::Dialog,
        icon::Icon,
    },
};

#[derive(Clone, Copy)]
pub struct Controls {
    link: Link,
    asked: RwSignal<Option<Asked>>,
}

#[derive(Clone)]
struct Asked {
    action: Action,
    question: Question,
    sent: RwSignal<Option<Sent>>,
}

impl Controls {
    pub fn new(link: Link) -> Self {
        Self {
            link,
            asked: RwSignal::new(None),
        }
    }

    pub fn press(self, action: &Action, sent: RwSignal<Option<Sent>>) {
        match self.link.press_as_agreed(action, None) {
            Press::Sent(ticket) => sent.set(Some(ticket)),

            Press::Asks(question) => self.asked.set(Some(Asked {
                action: action.clone(),
                question,
                sent,
            })),

            Press::Refused => sent.set(None),
        }
    }

    #[cfg(test)]
    pub fn question(self) -> Option<Question> {
        self.asked
            .with_untracked(|asked| Some(asked.as_ref()?.question.clone()))
    }

    pub fn answer_yes(self) {
        let Some(asked) = self.asked.get_untracked() else {
            return;
        };

        match self
            .link
            .press_as_agreed(&asked.action, Some(&asked.question))
        {
            Press::Sent(ticket) => {
                self.asked.set(None);
                asked.sent.set(Some(ticket));
            }

            Press::Asks(question) => self.asked.set(Some(Asked { question, ..asked })),

            Press::Refused => {
                self.asked.set(None);
                asked.sent.set(None);
            }
        }
    }
}

#[component]
pub fn ActionButton(
    #[prop(into)] action: Signal<Action>,
    #[prop(optional, into)] label: Option<Signal<String>>,
    #[prop(optional, into)] spoken: Signal<Option<String>>,
    #[prop(optional, into)] look: Signal<Look>,
    #[prop(default = None, into)] icon: Option<Icon>,
    #[prop(optional)] sent: Option<RwSignal<Option<Sent>>>,
) -> impl IntoView {
    let link = expect_link();
    let controls = expect_context::<Controls>();
    let sent = sent.unwrap_or_else(|| RwSignal::new(None::<Sent>));

    let outcome = link.outcome(sent.into());
    let refused = link.follow(Feed::Printer, move |session| {
        session
            .offer(&action.read())
            .reason()
            .map(ToString::to_string)
    });

    view! {
        <Button
            label=move || label.map_or_else(|| action.read().label(), |label| label.get())
            look
            icon
            spoken
            refused
            is_busy=move || outcome.get() == Outcome::Waiting
            adds_up=move || action.read().adds_up()
            on_press=move |()| controls.press(&action.get_untracked(), sent)
        />
    }
}

#[component]
pub fn Confirmation() -> impl IntoView {
    let link = expect_link();
    let controls = expect_context::<Controls>();
    let asked = controls.asked;

    let refused = link.follow(Feed::Printer, move |session| {
        asked.with(|asked| {
            session
                .offer(&asked.as_ref()?.action)
                .reason()
                .map(ToString::to_string)
        })
    });

    let dialog = move || {
        asked.get().map(|Asked { question, .. }| {
            let consequence = question.consequence;
            let yes = question.yes;
            let no = question.no;

            view! {
                <Dialog title=question.title on_close=move |()| asked.set(None)>
                    <p>{consequence.clone()}</p>
                    <div class="dialog-buttons">
                        <Button
                            label=no.clone()
                            is_first=true
                            on_press=move |()| asked.set(None)
                        />
                        <Button
                            label=yes.clone()
                            look=Look::Danger
                            refused
                            on_press=move |()| controls.answer_yes()
                        />
                    </div>
                </Dialog>
            }
        })
    };

    view! { {dialog} }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::bench::Bench;

    #[test]
    fn a_yes_to_a_print_that_has_changed_is_not_taken_but_asked_anew() {
        let bench = Bench::with(json!({
            "print_stats": {"filename": "benchy.gcode", "state": "printing"},
            "pause_resume": {"is_paused": false}
        }));
        let controls = Controls::new(bench.link);
        let sent = RwSignal::new(None);

        controls.press(&Action::Cancel, sent);
        bench.report(&json!({"print_stats": {"filename": "bracket.gcode"}}));
        bench.answer_everything();
        controls.answer_yes();

        assert_eq!(controls.question().unwrap().title, "Cancel bracket.gcode?");
        assert_eq!(bench.answer_everything(), []);
        assert!(sent.read_untracked().is_none());

        controls.answer_yes();

        assert_eq!(bench.answer_everything()[0].0, "printer.print.cancel");
        assert_eq!(controls.question(), None);
        assert!(sent.read_untracked().is_some());
    }
}
