use gpui::{
    App, Context, Entity, FocusHandle, IntoElement, Render, Subscription, WeakEntity, Window,
    prelude::*,
};
use tiller_client::Question;

use crate::ui::{
    controls::question_body,
    overlays::Overlays,
    parts::button::{Button, Look},
    skin::Skin,
};

type OnAnswer = Box<dyn FnOnce(bool, &mut Window, &mut App)>;

pub struct Asked {
    question: Question,
    overlays: Entity<Overlays>,
    no: FocusHandle,
    on_answer: Option<OnAnswer>,
    _put_away: Subscription,
}

pub fn ask(
    question: Question,
    overlays: &Entity<Overlays>,
    on_answer: impl FnOnce(bool, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> WeakEntity<Asked> {
    let title = question.title.clone();
    let (asked, no) = asked(question, overlays, on_answer, window, cx);
    let opened = asked.downgrade();

    overlays.update(cx, |overlays, cx| {
        overlays.open(title, asked, &no, window, cx);
    });
    opened
}

pub fn ask_above(
    question: Question,
    overlays: &Entity<Overlays>,
    on_answer: impl FnOnce(bool, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> WeakEntity<Asked> {
    let title = question.title.clone();
    let (asked, no) = asked(question, overlays, on_answer, window, cx);
    let opened = asked.downgrade();

    overlays.update(cx, |overlays, cx| {
        overlays.open_above(title, asked, &no, window, cx);
    });
    opened
}

fn asked(
    question: Question,
    overlays: &Entity<Overlays>,
    on_answer: impl FnOnce(bool, &mut Window, &mut App) + 'static,
    window: &Window,
    cx: &mut App,
) -> (Entity<Asked>, FocusHandle) {
    let no = cx.focus_handle().tab_stop(true);
    let asked = cx.new(|cx| Asked {
        question,
        overlays: overlays.clone(),
        no: no.clone(),
        on_answer: Some(Box::new(on_answer)),
        _put_away: cx.on_release_in(window, |asked: &mut Asked, window, cx| {
            if let Some(answer) = asked.on_answer.take() {
                answer(false, window, cx);
            }
        }),
    });

    (asked, no)
}

impl Asked {
    pub fn take_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.on_answer = None;
        self.close(window, cx);
    }

    fn answer(&mut self, is_agreed: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);

        if let Some(answer) = self.on_answer.take() {
            window.defer(cx, move |window, cx| answer(is_agreed, window, cx));
        }
    }

    fn close(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.overlays
            .update(cx, |overlays, cx| overlays.close(window, cx));
    }
}

impl Render for Asked {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let answering = |is_agreed| {
            let asked = cx.entity();

            move |window: &mut Window, cx: &mut App| {
                asked.update(cx, |asked, cx| asked.answer(is_agreed, window, cx));
            }
        };

        let no = Button::new("no", self.question.no.clone())
            .focus(&self.no)
            .on_press(answering(false));
        let yes = Button::new("yes", self.question.yes.clone())
            .look(Look::Danger)
            .on_press(answering(true));

        question_body(&self.question.consequence, no, yes, Skin::of(cx))
    }
}
