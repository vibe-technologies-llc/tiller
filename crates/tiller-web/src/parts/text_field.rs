use leptos::{ev::KeyboardEvent, prelude::*};

use super::fresh_id;

#[component]
pub fn TextField(
    #[prop(into)] label: Signal<String>,
    #[prop(optional, into)] placeholder: String,
    #[prop(into)] value: Signal<String>,
    #[prop(optional, into)] problem: Signal<Option<String>>,
    #[prop(optional, into)] help: Option<String>,
    #[prop(into)] on_type: Callback<String>,
    #[prop(optional, into)] on_enter: Option<Callback<()>>,
    #[prop(optional)] is_number: bool,
    #[prop(optional)] is_code: bool,
    #[prop(optional)] is_secret: bool,
) -> impl IntoView {
    let field_id = fresh_id("text");
    let problem_id = fresh_id("problem");
    let help_id = help.is_some().then(|| fresh_id("help"));
    let described_by = help_id.as_ref().map_or_else(
        || problem_id.clone(),
        |help_id| format!("{problem_id} {help_id}"),
    );

    let take_key = move |event: KeyboardEvent| {
        if event.key() == "Enter"
            && !event.repeat()
            && let Some(on_enter) = on_enter
        {
            on_enter.run(());
        }
    };

    view! {
        <div class="field">
            <label for=field_id.clone()>{label}</label>
            <input
                id=field_id
                class="text-field"
                class:number=is_number
                class:code-text=is_code
                type=if is_secret { "password" } else { "text" }
                inputmode=is_number.then_some("decimal")
                autocomplete=if is_secret { "new-password" } else { "off" }
                autocapitalize="off"
                spellcheck="false"
                placeholder=placeholder
                aria-invalid=move || problem.read().is_some().then_some("true")
                aria-describedby=described_by
                prop:value=value
                on:input=move |event| on_type.run(event_target_value(&event))
                on:keydown=take_key
            />
            <p class="field-problem" id=problem_id aria-live="polite">
                {problem}
            </p>
            {help.map(|help| view! { <p class="field-help" id=help_id>{help}</p> })}
        </div>
    }
}
