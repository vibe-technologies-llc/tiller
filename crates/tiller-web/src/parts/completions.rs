use leptos::{html, prelude::*};
use tiller_client::{CommandLine, Completion};
use web_sys::{ScrollIntoViewOptions, ScrollLogicalPosition};

#[component]
pub fn CompletionList(
    #[prop(into)] list: Signal<Vec<Completion>>,
    #[prop(into)] reached: Signal<Option<usize>>,
    id: String,
    #[prop(into)] on_take: Callback<usize>,
) -> impl IntoView {
    let list_id = id.clone();
    let options = move || {
        list.get()
            .into_iter()
            .enumerate()
            .map(|(index, completion)| {
                view! {
                    <Suggestion
                        id=id_of(&list_id, index)
                        completion
                        is_reached=Memo::new(move |_| reached.get() == Some(index))
                        on_take=move |()| on_take.run(index)
                    />
                }
            })
            .collect_view()
    };

    view! {
        <ul
            class="suggestions"
            role="listbox"
            id=id
            aria-label=CommandLine::SUGGESTIONS
            on:mousedown=move |event| event.prevent_default()
        >
            {options}
        </ul>
    }
}

pub fn id_of(list: &str, index: usize) -> String {
    format!("{list}-{index}")
}

#[component]
fn Suggestion(
    id: String,
    completion: Completion,
    is_reached: Memo<bool>,
    #[prop(into)] on_take: Callback<()>,
) -> impl IntoView {
    let option = NodeRef::<html::Li>::new();
    let [before, found, after] = completion.around_the_found().map(str::to_owned);

    Effect::new(move |_| {
        if let Some(option) = option.get().filter(|_| is_reached.get()) {
            let nearest = ScrollIntoViewOptions::new();

            nearest.set_block(ScrollLogicalPosition::Nearest);
            option.scroll_into_view_with_scroll_into_view_options(&nearest);
        }
    });

    view! {
        <li
            class="suggestion"
            role="option"
            id=id
            aria-selected=move || if is_reached.get() { "true" } else { "false" }
            node_ref=option
            on:click=move |_| on_take.run(())
        >
            <span class="suggestion-name">{before} <b>{found}</b> {after}</span>
            <span class="suggestion-words">{completion.words}</span>
        </li>
    }
}
