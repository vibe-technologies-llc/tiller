use leptos::{html, prelude::*};
use tiller_client::{
    CodeInk, Editor, FoundInstruction, ShownExplanation, ShownMistake, ShownParameter, code_within,
};

use super::{EditorDesk, Panel, Paper};
use crate::parts::{
    button::{Button, Look},
    toned,
};

fn inked(ink: CodeInk) -> String {
    format!("color:var({})", ink.css_variable())
}

fn prose(words: &str) -> impl IntoView + use<> {
    code_within(words)
        .map(|(part, is_code)| {
            let part = part.to_owned();

            if is_code {
                view! { <code>{part}</code> }.into_any()
            } else {
                part.into_any()
            }
        })
        .collect_view()
}

#[component]
pub fn Explained(desk: EditorDesk) -> impl IntoView {
    let explanation = desk.follow_the_text(Editor::explanation);

    move || match explanation.get() {
        Some(explained) => view! { <Explanation explained /> }.into_any(),
        None => view! { <p class="quiet">{ShownExplanation::NONE}</p> }.into_any(),
    }
}

#[component]
fn Explanation(explained: ShownExplanation) -> impl IntoView {
    let ShownExplanation {
        title,
        ink,
        summary,
        here,
        trouble,
        details,
        instead,
        needs,
        parameters,
    } = explained;

    let has_parameters = !parameters.is_empty();

    view! {
        <div class="explained">
            <p class="explained-title number" style=inked(ink)>{title}</p>
            <p>{prose(&summary)}</p>
            {here.map(|words| view! { <p class="explained-here">{prose(&words)}</p> })}
            {trouble
                .map(|words| {
                    view! { <p class="state" data-tone="warning">{prose(&words)}</p> }
                })}
            {has_parameters
                .then(|| {
                    view! {
                        <dl class="explained-parameters">
                            {parameters
                                .into_iter()
                                .map(|parameter| view! { <Parameter parameter /> })
                                .collect_view()}
                        </dl>
                    }
                })}
            {instead
                .map(|words| {
                    view! { <p>{ShownExplanation::INSTEAD} ": " {prose(&words)}</p> }
                })}
            {details.map(|words| view! { <p class="quiet">{prose(&words)}</p> })}
            {needs.map(|words| view! { <p class="quiet">{prose(&words)}</p> })}
        </div>
    }
}

#[component]
fn Parameter(parameter: ShownParameter) -> impl IntoView {
    view! {
        <div data-given=parameter.is_given>
            <dt class="number">{parameter.name}</dt>
            <dd>
                {prose(&parameter.meaning)}
                <span class="explained-value">{parameter.value}</span>
            </dd>
        </div>
    }
}

#[component]
pub fn Hint(paper: Paper) -> impl IntoView {
    let in_a_line = paper
        .desk()
        .follow_the_text(|editor| editor.explanation().map(|explained| explained.in_a_line()));

    view! {
        <Show when=move || in_a_line.read().is_some()>
            <button
                type="button"
                class="editor-hint"
                aria-label=move || {
                    format!("{}. {}", ShownExplanation::TITLE, in_a_line.get().unwrap_or_default())
                }
                on:click=move |_| paper.turn_over(Panel::Explanation)
            >
                {in_a_line}
            </button>
        </Show>
    }
}

#[component]
pub fn MistakeList(paper: Paper) -> impl IntoView {
    let desk = paper.desk();
    let words = desk.follow_the_text(|editor| editor.mistakes_in_words());
    let mistakes = desk.follow_the_text(|editor| editor.mistakes());

    let go_to = move |index: usize| {
        desk.turn(|editor| editor.go_to_a_mistake(index));
        paper.go_back_to_the_text();
    };
    let mend = move |index: usize| {
        desk.turn(|editor| editor.mend(index));
        paper.typing.show();
    };

    view! {
        <p class="quiet" role="status">{words}</p>
        <ul class="mistakes">
            <For each=move || mistakes.get() key=|mistake| format!("{mistake:?}") let(mistake)>
                <MistakeLine mistake on_go=go_to on_mend=mend />
            </For>
        </ul>
    }
}

#[component]
fn MistakeLine(
    mistake: ShownMistake,
    #[prop(into)] on_go: Callback<usize>,
    #[prop(into)] on_mend: Callback<usize>,
) -> impl IntoView {
    let index = mistake.index;
    let place = mistake.place.clone();

    let way_there = if mistake.line.is_some() {
        view! {
            <button type="button" class="link mistake-place" on:click=move |_| on_go.run(index)>
                {place}
            </button>
        }
        .into_any()
    } else {
        view! { <span class="quiet">{place}</span> }.into_any()
    };

    view! {
        <li class="mistake">
            <p class="mistake-title">{prose(&mistake.title)}</p>
            <p class="mistake-about">
                {way_there}
                <span class="state" data-tone=toned(mistake.tone)>
                    {format!("{}. {}.", mistake.severity, mistake.certainty)}
                </span>
                {mistake.times.map(|times| view! { <span class="quiet">{times}</span> })}
            </p>
            <p class="quiet">{prose(&mistake.explanation)}</p>
            {mistake
                .fix
                .map(|label| view! { <Button label on_press=move |()| on_mend.run(index) /> })}
        </li>
    }
}

#[component]
pub fn LookUp(paper: Paper) -> impl IntoView {
    let desk = paper.desk();
    let words = RwSignal::new(String::new());
    let field = NodeRef::<html::Input>::new();

    let found = desk.follow_the_text(move |editor| editor.look_up(&words.read()));
    let has_found_nothing =
        Memo::new(move |_| found.read().is_empty() && !words.read().trim().is_empty());

    Effect::new(move |_| {
        if paper.panel.get() == Some(Panel::LookUp) {
            request_animation_frame(move || {
                if let Some(field) = field.get_untracked() {
                    let _it_is_only_focus = field.focus();
                }
            });
        }
    });

    let put_in = move |found: FoundInstruction| {
        desk.turn(|editor| editor.put_in(&found));
        paper.go_back_to_the_text();
    };

    view! {
        <div class="look-up">
            <input
                class="search"
                type="search"
                aria-label=FoundInstruction::LABEL
                placeholder=FoundInstruction::PLACEHOLDER
                autocomplete="off"
                spellcheck="false"
                prop:value=words
                node_ref=field
                on:input=move |event| words.set(event_target_value(&event))
            />
            <Show when=move || has_found_nothing.get()>
                <p class="quiet">{FoundInstruction::NONE}</p>
            </Show>
            <ul class="looked-up">
                <For each=move || found.get() key=|found| found.name.clone() let(found)>
                    <FoundLine found on_put_in=put_in />
                </For>
            </ul>
        </div>
    }
}

#[component]
fn FoundLine(
    found: FoundInstruction,
    #[prop(into)] on_put_in: Callback<FoundInstruction>,
) -> impl IntoView {
    let refused = found.refused().map(str::to_owned);
    let spoken = format!("{}: {}", FoundInstruction::PUT_IN, found.example);
    let FoundInstruction {
        name,
        summary,
        example,
        ink,
        ..
    } = found.clone();

    let has_an_example = example != name;

    view! {
        <li>
            <div class="looked-up-words">
                <p class="number" style=inked(ink)>{name}</p>
                <p>{prose(&summary)}</p>
                {has_an_example.then(|| view! { <p class="quiet number">{example}</p> })}
            </div>
            <Button
                label=FoundInstruction::PUT_IN
                look=Look::Plain
                spoken=Some(spoken)
                refused=Signal::stored(refused)
                on_press=move |()| on_put_in.run(found.clone())
            />
        </li>
    }
}
