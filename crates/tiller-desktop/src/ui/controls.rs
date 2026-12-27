use gpui::{
    App, Context, Entity, FocusHandle, IntoElement, Render, SharedString, Subscription, Task,
    Window, div, prelude::*, px,
};
use tiller_client::{Action, Changes, Question, Step, Topic};

use crate::{
    connection::{Answer, Connection, Feed, Heard, Press, Watch},
    ui::{
        overlays::Overlays,
        parts::{
            button::{Button, Look},
            icon::Icon,
        },
        skin::Skin,
    },
};

#[derive(Clone)]
pub struct Controls {
    pub connection: Entity<Connection>,
    pub overlays: Entity<Overlays>,
}

type OnSent = Box<dyn Fn(Answer, &mut App)>;

pub struct ActionButton {
    controls: Controls,
    action: Action,
    label: SharedString,
    spoken: Option<SharedString>,
    look: Look,
    is_filling: bool,
    icon: Option<Icon>,
    held_back: Option<SharedString>,
    refused: Watch<Option<SharedString>>,
    waiting: Option<Task<()>>,
}

struct Confirmation {
    controls: Controls,
    action: Action,
    question: Question,
    refused: Watch<Option<SharedString>>,
    no: FocusHandle,
    on_sent: OnSent,
    _looked_up: Subscription,
}

impl Controls {
    pub fn press(
        &self,
        action: &Action,
        on_sent: impl Fn(Answer, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) {
        let press = self.connection.update(cx, |connection, cx| {
            connection.press_as_agreed(action, None, cx)
        });

        match press {
            Press::Sent(answer) => on_sent(answer, cx),

            Press::Asks(question) => {
                self.ask(action.clone(), question, Box::new(on_sent), window, cx);
            }

            Press::Refused => {}
        }
    }

    fn ask(
        &self,
        action: Action,
        question: Question,
        on_sent: OnSent,
        window: &mut Window,
        cx: &mut App,
    ) {
        let title = question.title.clone();
        let asked = cx.new(|cx| Confirmation {
            controls: self.clone(),
            refused: refusal_of_a_yes(&self.connection, action.clone(), cx),
            action,
            question,
            no: cx.focus_handle().tab_stop(true),
            on_sent,
            _looked_up: cx.subscribe(
                &self.connection,
                |asked: &mut Confirmation, connection, Heard(changes), cx| {
                    asked.show_what_was_looked_up(&connection, changes, cx);
                },
            ),
        });
        let no = asked.read(cx).no.clone();

        self.overlays.update(cx, |overlays, cx| {
            overlays.open(title, asked, &no, window, cx);
        });
    }
}

impl Confirmation {
    fn show_what_was_looked_up(
        &mut self,
        connection: &Entity<Connection>,
        changes: &Changes,
        cx: &mut Context<Self>,
    ) {
        if !self.question.is_provisional || !changes.is_about(Topic::Checks) {
            return;
        }

        let now = connection
            .read(cx)
            .read(|session| session.offer(&self.action).question().cloned());

        if let Some(question) = now {
            self.question = question;
            cx.notify();
        }
    }

    fn answer_yes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let press = self.controls.connection.update(cx, |connection, cx| {
            connection.press_as_agreed(&self.action, Some(&self.question), cx)
        });

        match press {
            Press::Asks(question) => {
                let title = question.title.clone();
                let (view, no) = (cx.entity(), self.no.clone());

                self.question = question;
                self.controls.overlays.update(cx, |overlays, cx| {
                    overlays.open(title, view, &no, window, cx);
                });
                cx.notify();
            }

            Press::Sent(answer) => {
                self.close(window, cx);
                (self.on_sent)(answer, cx);
            }

            Press::Refused => self.close(window, cx),
        }
    }

    fn close(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.controls
            .overlays
            .update(cx, |overlays, cx| overlays.close(window, cx));
    }
}

impl Render for Confirmation {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let overlays = self.controls.overlays.clone();
        let asked = cx.entity();

        let no = Button::new("no", self.question.no.clone())
            .focus(&self.no)
            .on_press(move |window, cx| {
                overlays.update(cx, |overlays, cx| overlays.close(window, cx));
            });
        let yes = Button::new("yes", self.question.yes.clone())
            .look(Look::Danger)
            .refused(self.refused.get().clone())
            .on_press(move |window, cx| {
                asked.update(cx, |asked, cx| asked.answer_yes(window, cx));
            });

        question_body(&self.question.consequence, no, yes, Skin::of(cx))
    }
}

pub fn question_body(consequence: &str, no: Button, yes: Button, skin: Skin) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(div().text_color(skin.muted).child(consequence.to_owned()))
        .child(
            div()
                .flex()
                .flex_wrap()
                .justify_end()
                .gap(px(8.0))
                .pt(px(8.0))
                .child(no)
                .child(yes),
        )
}

impl ActionButton {
    pub fn new(controls: Controls, action: Action, look: Look, cx: &mut Context<Self>) -> Self {
        Self {
            refused: refusal_of(&controls.connection, action.clone(), cx),
            controls,
            label: action.label().into(),
            spoken: None,
            action,
            look,
            is_filling: false,
            icon: None,
            held_back: None,
            waiting: None,
        }
    }

    pub fn for_a_step(controls: Controls, step: &Step, cx: &mut Context<Self>) -> Self {
        Self::new(controls, step.action.clone(), Look::Plain, cx)
            .named(step.shown.clone(), step.spoken.clone())
            .filling()
    }

    pub fn filling(self) -> Self {
        Self {
            is_filling: true,
            ..self
        }
    }

    pub fn named(self, label: impl Into<SharedString>, spoken: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            spoken: Some(spoken.into()),
            ..self
        }
    }

    pub fn dress(&mut self, look: Look, cx: &mut Context<Self>) {
        if self.look != look {
            self.look = look;
            cx.notify();
        }
    }

    pub fn turn_into(&mut self, action: Action, label: &str, cx: &mut Context<Self>) {
        if self.action != action || self.label != label {
            self.refused = refusal_of(&self.controls.connection, action.clone(), cx);
            self.action = action;
            self.label = label.to_owned().into();
            cx.notify();
        }
    }

    pub fn take(&mut self, step: &Step, cx: &mut Context<Self>) {
        self.spoken = Some(step.spoken.clone().into());
        self.turn_into(step.action.clone(), &step.shown, cx);
    }

    pub fn draw_as(&mut self, icon: Icon, cx: &mut Context<Self>) {
        self.icon = Some(icon);
        cx.notify();
    }

    pub fn hold_back(&mut self, reason: Option<SharedString>, cx: &mut Context<Self>) {
        if self.held_back != reason {
            self.held_back = reason;
            cx.notify();
        }
    }

    pub fn press(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.waiting.is_some() && !self.action.adds_up() {
            return;
        }

        let button = cx.weak_entity();
        let on_sent = move |answer: Answer, cx: &mut App| {
            let _the_button_may_be_gone = button.update(cx, |button, cx| {
                button.wait_for(answer, cx);
            });
        };
        let (controls, action) = (self.controls.clone(), self.action.clone());

        window.defer(cx, move |window, cx| {
            controls.press(&action, on_sent, window, cx);
        });
    }

    fn wait_for(&mut self, answer: Answer, cx: &mut Context<Self>) {
        self.waiting = Some(cx.spawn(async move |this, cx| {
            let _any_answer_ends_the_wait = answer.recv().await;

            let _the_button_may_be_gone = this.update(cx, |button, cx| {
                button.waiting = None;
                cx.notify();
            });
        }));

        cx.notify();
    }
}

impl Render for ActionButton {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let button = cx.entity();
        let refused = self
            .held_back
            .clone()
            .or_else(|| self.refused.get().clone());
        let spoken = self.spoken.clone().unwrap_or_else(|| self.label.clone());
        let face = match self.icon {
            Some(icon) => Button::icon_only("action", spoken, icon),
            None => Button::new("action", self.label.clone()).spoken(self.spoken.clone()),
        };

        face.look(self.look)
            .filling(self.is_filling)
            .refused(refused)
            .busy(self.waiting.is_some())
            .on_press(move |window, cx| {
                button.update(cx, |button, cx| button.press(window, cx));
            })
    }
}

fn refusal_of_a_yes<V: 'static>(
    connection: &Entity<Connection>,
    action: Action,
    cx: &mut Context<V>,
) -> Watch<Option<SharedString>> {
    Watch::new(connection, Feed::Printer, cx, move |session| {
        session
            .refuses_a_yes(&action)
            .map(|reason| reason.to_string().into())
    })
}

pub fn refusal_of<V: 'static>(
    connection: &Entity<Connection>,
    action: Action,
    cx: &mut Context<V>,
) -> Watch<Option<SharedString>> {
    Watch::new(connection, Feed::Printer, cx, move |session| {
        session
            .offer(&action)
            .reason()
            .map(|reason| reason.to_string().into())
    })
}
