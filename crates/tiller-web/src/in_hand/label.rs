use leptos::prelude::*;
use tiller_client::{DropWords, Icon};

use super::{Held, InHand, hand::Hand};
use crate::parts::icon::Glyph;

#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub name: String,
    pub icon: Icon,
    pub count: usize,
    pub says: Option<DropWords>,
    pub hint: Option<&'static str>,
    pub opens: bool,
}

impl Said {
    pub fn of(hand: &Hand) -> Option<Self> {
        let (name, icon, count, hint) = match hand.held()? {
            Held::Items { items, icon } => {
                let name = match items.as_slice() {
                    [one] => one.name().to_owned(),
                    several => format!("{} items", several.len()),
                };

                (name, *icon, items.len(), Some(DropWords::ITEMS_HINT))
            }

            Held::Queued { name } => (name.clone(), Icon::Viewer, 1, None),

            Held::Arrivals => return None,
        };

        Some(Self {
            name,
            icon,
            count,
            says: hand.says().cloned(),
            hint,
            opens: hand.is_about_to_open(),
        })
    }
}

#[component]
pub fn Verdict(says: DropWords, opens: bool) -> impl IntoView {
    let icon = if says.is_refused {
        Icon::Close
    } else {
        Icon::Check
    };

    view! {
        <span class="drop-verdict" data-refused=says.is_refused>
            <Glyph icon />
            <span>{says.words}</span>
            {opens
                .then(|| view! { <span class="drop-hint">"· " {DropWords::HOLD_TO_OPEN}</span> })}
        </span>
    }
}

#[component]
pub fn Label() -> impl IntoView {
    let in_hand = expect_context::<InHand>();

    let said = Memo::new(move |_| {
        if in_hand.is_away.get() {
            return None;
        }

        in_hand.hand.with(Said::of)
    });

    move || {
        said.get().map(|said| {
            let is_refused = said.says.as_ref().is_some_and(|says| says.is_refused);
            let is_aimed = said.says.is_some();
            let line = match (said.says, said.hint) {
                (Some(says), _) => Some(view! { <Verdict says opens=said.opens /> }.into_any()),

                (None, hint) => {
                    hint.map(|hint| view! { <span class="drop-hint">{hint}</span> }.into_any())
                }
            };

            view! {
                <div
                    class="in-hand"
                    aria-hidden="true"
                    data-aimed=is_aimed
                    data-refused=is_refused
                    data-finger=move || in_hand.pointer.get().is_a_finger
                    style=move || placed(in_hand)
                >
                    <span class="in-hand-face">
                        <Glyph icon=said.icon />
                        {(said.count > 1)
                            .then(|| view! { <span class="in-hand-count">{said.count}</span> })}
                    </span>
                    <span class="in-hand-text">
                        <span class="in-hand-name">{said.name}</span>
                        {line}
                    </span>
                </div>
            }
        })
    }
}

fn placed(in_hand: InHand) -> String {
    let pointer = in_hand.pointer.get();
    let below_the_header = document()
        .query_selector(".header")
        .ok()
        .flatten()
        .map_or(0.0, |header| header.get_bounding_client_rect().bottom());

    format!(
        "--x:{}px;--y:{}px;--head:{below_the_header}px",
        pointer.x, pointer.y
    )
}
