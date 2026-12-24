use leptos::prelude::*;
use tiller_client::{Editor, Question};

use super::Paper;
use crate::{
    parts::{
        button::{Button, Look},
        dialog::Dialog,
    },
    routes::Router,
};

#[component]
pub fn Questions(paper: Paper) -> impl IntoView {
    let desk = paper.desk();
    let router = expect_context::<Router>();

    let of_saving = desk.follow_the_text(|editor| editor.question());
    let of_leaving = Memo::new(move |_| {
        desk.departing()
            .read()
            .is_some()
            .then(|| desk.read(Editor::leaving))
            .flatten()
    });

    let answer = move |is_agreed: bool| {
        desk.change(|editor, session| editor.answer(is_agreed, session));
        set_timeout(
            move || paper.typing.take_the_focus(),
            std::time::Duration::from_millis(20),
        );
    };
    let leave = move |is_agreed: bool| {
        if is_agreed && let Some(departure) = desk.leave() {
            router.leave_for(&departure);
        } else {
            desk.stay();
        }
    };

    view! {
        {move || of_saving.get().map(|question| view! { <Asked question on_answer=answer /> })}
        {move || of_leaving.get().map(|question| view! { <Asked question on_answer=leave /> })}
    }
}

#[component]
fn Asked(question: Question, #[prop(into)] on_answer: Callback<bool>) -> impl IntoView {
    let Question {
        title,
        consequence,
        yes,
        no,
        ..
    } = question;

    view! {
        <Dialog title on_close=move |()| on_answer.run(false)>
            <p>{consequence.clone()}</p>
            <div class="dialog-buttons">
                <Button
                    label=no.clone()
                    is_first=true
                    on_press=move |()| on_answer.run(false)
                />
                <Button
                    label=yes.clone()
                    look=Look::Danger
                    on_press=move |()| on_answer.run(true)
                />
            </div>
        </Dialog>
    }
}
