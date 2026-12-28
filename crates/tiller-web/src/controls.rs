use leptos::prelude::*;
use tiller_client::{Action, Question, Topic};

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

    pub fn show_what_was_looked_up(self, now: Option<Question>) {
        let shown = self
            .asked
            .get_untracked()
            .filter(|asked| asked.question.is_provisional);

        let Some(shown) = shown else {
            return;
        };

        if let Some(question) = now.filter(|now| *now != shown.question) {
            self.asked.set(Some(Asked { question, ..shown }));
        }
    }

    pub fn leave_printer(self) {
        self.asked.set(None);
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
    #[prop(optional, into)] icon: Signal<Option<Icon>>,
    #[prop(optional, into)] held_back: Signal<Option<String>>,
    #[prop(optional)] sent: Option<RwSignal<Option<Sent>>>,
) -> impl IntoView {
    let link = expect_link();
    let controls = expect_context::<Controls>();
    let sent = sent.unwrap_or_else(|| RwSignal::new(None::<Sent>));

    let outcome = link.outcome(sent.into());
    let refused = link.follow(Feed::Printer, move |session| {
        held_back.get().or_else(|| {
            session
                .offer(&action.read())
                .reason()
                .map(ToString::to_string)
        })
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
                .refuses_a_yes(&asked.as_ref()?.action)
                .map(|reason| reason.to_string())
        })
    });

    let looked_up = link.follow(Feed::Topic(Topic::Checks), move |session| {
        asked.with(|asked| session.offer(&asked.as_ref()?.action).question().cloned())
    });

    Effect::new(move |_| controls.show_what_was_looked_up(looked_up.get()));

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

    #[test]
    fn what_was_looked_up_takes_the_place_of_the_question_that_waits_for_it() {
        let bench = Bench::beside_tillerd(json!({
            "print_stats": {"filename": "", "state": "standby"},
            "virtual_sdcard": {"progress": 0.0}
        }));
        let controls = Controls::new(bench.link);
        let start = Action::Start {
            file: "benchy.gcode".to_owned(),
        };

        controls.press(&start, RwSignal::new(None));

        let at_first = controls.question().unwrap();
        let asked = bench.answer_everything();

        let looked_up = bench
            .link
            .read(|session| session.offer(&start).question().cloned());

        controls.show_what_was_looked_up(looked_up);

        let then = controls.question().unwrap();

        assert!(at_first.is_provisional);
        assert_eq!(asked[0].0, "tiller.files.check");
        assert!(!then.is_provisional);
        assert!(then.consequence.contains("is not known"));
    }
}
