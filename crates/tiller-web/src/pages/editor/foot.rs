use leptos::prelude::*;
use tiller_client::{Editor, ShownSaving, Tone};

use super::{Panel, Paper};
use crate::{
    browser::since_the_epoch,
    controls::ActionButton,
    parts::{
        button::{Button, Look},
        progress::Progress,
        toned,
    },
};

#[component]
pub fn Foot(paper: Paper) -> impl IntoView {
    let desk = paper.desk();

    let place = desk.follow_the_text(|editor| editor.place_in_words());
    let mistakes = desk.follow_the_text(|editor| editor.mistakes_in_words());
    let saving = desk.follow_the_text(|editor| editor.saving(since_the_epoch()));
    let is_waiting = desk.follow_the_text(|editor| editor.is_waiting_to_be_checked());
    let restart = desk.follow_the_text(|editor| editor.after_saving());
    let fraction = desk.fraction();
    let refused = desk.refused();

    view! {
        <footer class="editor-foot">
            <p class="editor-place figures quiet">{place}</p>
            <div class="editor-found">
                <Button
                    label=mistakes
                    look=Look::Bare
                    on_press=move |()| paper.turn_over(Panel::Mistakes)
                />
            </div>
            <Show when=move || fraction.read().is_some()>
                <div class="editor-working is-late">
                    <Progress
                        label=mistakes
                        fraction=move || fraction.get().unwrap_or_default()
                        shown=mistakes
                    />
                </div>
            </Show>
            <SavingLine saving />
            <p class="editor-refused" role="status">{refused}</p>
            <Show when=move || is_waiting.get()>
                <div class="cluster is-late">
                    <Button
                        label=ShownSaving::WITHOUT_THE_CHECK
                        on_press=move |()| desk.change(Editor::save_without_the_check)
                    />
                    <Button
                        label=ShownSaving::CALL_OFF
                        on_press=move |()| desk.turn(Editor::call_off_saving)
                    />
                </div>
            </Show>
            {move || restart.get().map(|action| view! { <ActionButton action /> })}
        </footer>
    }
}

#[component]
pub fn SavingLine(#[prop(into)] saving: Signal<Option<ShownSaving>>) -> impl IntoView {
    let words = Memo::new(move |_| {
        saving
            .read()
            .as_ref()
            .map_or_default(|shown| shown.words.clone())
    });
    let tone = Memo::new(move |_| {
        saving
            .read()
            .as_ref()
            .map_or(Tone::Quiet, |shown| shown.tone)
    });
    let fraction = Memo::new(move |_| saving.read().as_ref().and_then(|shown| shown.fraction));

    view! {
        <div class="editor-saving">
            <p class="state" role="status" data-tone=move || toned(tone.get())>{words}</p>
            <Show when=move || fraction.read().is_some()>
                <Progress
                    label=words
                    fraction=move || fraction.get().unwrap_or_default()
                    shown=words
                />
            </Show>
        </div>
    }
}
