use leptos::{ev::KeyboardEvent, prelude::*};

use super::{
    fresh_id,
    glow::Glow,
    icon::{Glyph, Icon},
    tooltip::Tipped,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Plain,
    Primary,
    Danger,
    Bare,
}

impl Look {
    fn class(self) -> &'static str {
        match self {
            Self::Plain => "button",
            Self::Primary => "button primary",
            Self::Danger => "button danger",
            Self::Bare => "button bare",
        }
    }
}

fn in_words(is_so: bool) -> &'static str {
    if is_so { "true" } else { "false" }
}

fn way_to_go(is_open: bool) -> Icon {
    if is_open { Icon::Up } else { Icon::Down }
}

pub fn ignore_a_held_key(event: &KeyboardEvent) {
    if event.repeat() && event.key() == "Enter" {
        event.prevent_default();
    }
}

#[component]
pub fn Button(
    #[prop(into)] label: Signal<String>,
    #[prop(optional, into)] look: Signal<Look>,
    #[prop(optional, into)] icon: Signal<Option<Icon>>,
    #[prop(default = None, into)] glow: Option<[u8; 3]>,
    #[prop(optional, into)] expanded: Signal<Option<bool>>,
    #[prop(optional, into)] spoken: Signal<Option<String>>,
    #[prop(optional, into)] refused: Signal<Option<String>>,
    #[prop(optional)] is_first: bool,
    #[prop(optional, into)] is_busy: Signal<bool>,
    #[prop(optional, into)] adds_up: Signal<bool>,
    #[prop(into)] on_press: Callback<()>,
) -> impl IntoView {
    let reason_id = fresh_id("reason");
    let described_by = reason_id.clone();

    view! {
        <Tipped
            text=refused
            id=reason_id
            children=move |tip| {
                let press = move |_| {
                    if refused.read_untracked().is_some() {
                        tip.show();
                    } else if adds_up.get_untracked() || !is_busy.get_untracked() {
                        on_press.run(());
                    }
                };

                view! {
                    <button
                        type="button"
                        class=move || look.get().class()
                        aria-label=spoken
                        aria-expanded=move || expanded.get().map(in_words)
                        aria-disabled=move || refused.read().is_some().then_some("true")
                        aria-busy=move || is_busy.get().then_some("true")
                        aria-describedby=move || {
                            refused.read().is_some().then(|| described_by.clone())
                        }
                        data-focus-first=is_first
                        on:keydown=move |event| ignore_a_held_key(&event)
                        on:click=press
                    >
                        {move || icon.get().map(|icon| view! { <Glyph icon /> })}
                        {glow.map(|glow| view! { <Glow glow=Some(glow) /> })}
                        <span>{label}</span>
                        {move || {
                            expanded.get().map(|is_open| view! { <Glyph icon=way_to_go(is_open) /> })
                        }}
                    </button>
                }
                    .into_any()
            }
        />
    }
}

#[component]
pub fn IconButton(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] icon: Signal<Icon>,
    #[prop(optional, into)] expanded: Signal<Option<bool>>,
    #[prop(optional, into)] refused: Signal<Option<String>>,
    #[prop(into)] on_press: Callback<()>,
) -> impl IntoView {
    let tip_id = fresh_id("tip");
    let described_by = tip_id.clone();
    let text = Signal::derive(move || Some(refused.get().unwrap_or_else(|| label.get())));

    view! {
        <Tipped
            text
            id=tip_id
            children=move |tip| {
                let press = move |_| {
                    if refused.read_untracked().is_some() {
                        tip.show();
                    } else {
                        on_press.run(());
                    }
                };

                view! {
                    <button
                        type="button"
                        class="icon-button"
                        aria-label=label
                        aria-expanded=move || expanded.get().map(in_words)
                        aria-disabled=move || refused.read().is_some().then_some("true")
                        aria-describedby=move || {
                            refused.read().is_some().then(|| described_by.clone())
                        }
                        on:click=press
                    >
                        <Glyph icon />
                    </button>
                }
                    .into_any()
            }
        />
    }
}

#[cfg(test)]
mod tests {
    const PRESSED: [&str; 8] = [
        ".button",
        ".icon-button",
        ".toggle",
        ".menu-item",
        ".nav-link",
        ".crumb",
        ".option",
        ".segment",
    ];

    #[test]
    fn what_is_pressed_shows_it_while_it_is_held_down() {
        let rules = include_str!("../../tiller.css");
        let fill = rules.find("  background: var(--pressed);").unwrap();

        let selectors = &rules[rules[..fill].rfind('}').unwrap()..fill];

        for control in PRESSED {
            assert!(
                selectors
                    .split([',', '(', ')'])
                    .any(|name| name.trim() == control),
                "{control} does not show that it is held down"
            );
        }

        assert!(selectors.contains(":active"));
    }
}
