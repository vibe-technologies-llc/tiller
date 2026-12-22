use leptos::prelude::*;
use tiller_client::Notice;

use super::{button::IconButton, icon::Icon};

const MOST_AT_ONCE: usize = 3;

#[derive(Clone, Copy)]
pub struct Toasts(RwSignal<Pile>);

#[derive(Clone, Debug, Default)]
struct Pile {
    last_id: u32,
    toasts: Vec<Toast>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Toast {
    id: u32,
    notice: Notice,
    times: u32,
}

impl Pile {
    fn add(&mut self, notice: Notice) {
        let known = self
            .toasts
            .iter()
            .position(|toast| toast.notice == notice)
            .map(|index| self.toasts.remove(index));

        self.last_id += 1;
        self.toasts.push(Toast {
            id: self.last_id,
            notice,
            times: known.map_or(1, |known| known.times + 1),
        });

        let too_many = self.toasts.len().saturating_sub(MOST_AT_ONCE);

        self.toasts.drain(..too_many);
    }

    fn dismiss(&mut self, id: u32) {
        self.toasts.retain(|toast| toast.id != id);
    }
}

impl Default for Toasts {
    fn default() -> Self {
        Self(RwSignal::new(Pile::default()))
    }
}

impl Toasts {
    pub fn show(self, notice: Notice) {
        self.0.update(|pile| pile.add(notice));
    }
}

#[component]
pub fn ToastPile(toasts: Toasts) -> impl IntoView {
    let pile = toasts.0;

    view! {
        <div class="toasts" role="alert">
            <For
                each=move || pile.get().toasts
                key=|toast| toast.id
                children=move |Toast { id, notice, times }| {
                    view! {
                        <div class="toast">
                            <div class="toast-text">
                                <p class="toast-title">
                                    {notice.title}
                                    {(times > 1)
                                        .then(|| {
                                            view! { <span class="number">" × " {times}</span> }
                                        })}
                                </p>
                                <p class="toast-words">{notice.words}</p>
                            </div>
                            <IconButton
                                label="Dismiss"
                                icon=Icon::Close
                                on_press=move |()| pile.update(|pile| pile.dismiss(id))
                            />
                        </div>
                    }
                }
            />
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notice(title: &str) -> Notice {
        Notice {
            title: title.to_owned(),
            words: "Must home axis first".to_owned(),
        }
    }

    fn shown(pile: &Pile) -> Vec<(&str, u32)> {
        pile.toasts
            .iter()
            .map(|toast| (toast.notice.title.as_str(), toast.times))
            .collect()
    }

    #[test]
    fn the_same_refusal_is_counted_and_the_oldest_makes_room() {
        let mut pile = Pile::default();

        for title in ["Move X", "Pause", "Move X", "Resume", "Print"] {
            pile.add(notice(title));
        }

        assert_eq!(shown(&pile), [("Move X", 2), ("Resume", 1), ("Print", 1)]);

        pile.dismiss(pile.toasts[0].id);

        assert_eq!(shown(&pile), [("Resume", 1), ("Print", 1)]);
    }
}
