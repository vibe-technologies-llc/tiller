use std::sync::Arc;

use leptos::prelude::*;
use tiller_client::{LineKind, ShownLine};

#[component]
pub fn ChangedLines(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] lines: Signal<Arc<[ShownLine]>>,
) -> impl IntoView {
    view! {
        <div class="changed-lines" role="region" aria-label=label tabindex="0">
            <div role="list">{move || lines.get().iter().map(shown).collect_view()}</div>
        </div>
    }
}

fn shown(line: &ShownLine) -> impl IntoView + use<> {
    let in_words = line.in_words();
    let ShownLine { kind, number, text } = line.clone();

    view! {
        <div role="listitem" data-kind=kind_of(kind)>
            <span class="unseen">{in_words}</span>
            <span class="changed-number" aria-hidden="true">
                {number}
            </span>
            <span class="changed-sign" aria-hidden="true">
                {kind.sign()}
            </span>
            <span class="changed-text" aria-hidden="true">
                {text}
            </span>
        </div>
    }
}

fn kind_of(kind: LineKind) -> &'static str {
    match kind {
        LineKind::Kept => "kept",
        LineKind::Added => "added",
        LineKind::Removed => "removed",
        LineKind::LeftOut => "left-out",
    }
}
