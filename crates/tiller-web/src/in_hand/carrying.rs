use std::time::Duration;

use leptos::{
    ev::{self, DragEvent},
    prelude::*,
};
use wasm_bindgen::JsCast as _;
use web_sys::{Element, Node};

use super::{
    Held, InHand, Pointer, Target,
    arrivals::{ArrivalsPlace, brings_files, upload},
    label::Label,
};
use crate::{
    browser::uptime,
    controls::Controls,
    link::{Outcome, expect_link},
    pages::{FilesView, UploadDesk},
    routes::{Route, Router},
};

const LOOKS_EVERY: Duration = Duration::from_millis(100);
const INTO: &str = "data-into";
const LINK: &str = "data-link";

fn element_under(event: &DragEvent) -> Option<Element> {
    let node = event.target()?.dyn_into::<Node>().ok()?;

    node.clone()
        .dyn_into::<Element>()
        .ok()
        .or_else(|| node.parent_element())
}

fn attribute_above(element: &Element, attribute: &str) -> Option<String> {
    element
        .closest(&format!("[{attribute}]"))
        .ok()
        .flatten()?
        .get_attribute(attribute)
}

fn target_under(event: &DragEvent, page: Option<tiller_client::FilePath>) -> Option<Target> {
    let element = element_under(event)?;

    let folder = attribute_above(&element, INTO)
        .and_then(|path| tiller_client::FilePath::parse(&path))
        .map(Target::Folder);
    let link = attribute_above(&element, LINK)
        .and_then(|slug| {
            tiller_client::Page::ALL
                .into_iter()
                .find(|page| page.slug() == slug)
        })
        .map(Target::Link);

    folder.or(link).or_else(|| page.map(Target::Page))
}

#[component]
pub fn Carrying() -> impl IntoView {
    let in_hand = expect_context::<InHand>();

    listen(in_hand);
    open_what_is_held_over(in_hand);
    land_what_was_done(in_hand);

    view! {
        <span class="drag-nothing" aria-hidden="true" node_ref=in_hand.nothing_to_show></span>
        <ArrivalsPlace />
        <Label />
    }
}

fn open_what_is_held_over(in_hand: InHand) {
    let router = expect_context::<Router>();
    let view = expect_context::<FilesView>();
    let is_dragged = Memo::new(move |_| {
        in_hand
            .hand
            .with(|hand| matches!(hand.held(), Some(Held::Items { .. } | Held::Arrivals)))
    });

    Effect::new(move |before: Option<Option<IntervalHandle>>| {
        if let Some(Some(interval)) = before {
            interval.clear();
        }

        if !is_dragged.get() {
            return None;
        }

        set_interval_with_handle(
            move || match in_hand.change(|hand| hand.open_what_was_held_over(uptime())) {
                Some(Target::Folder(folder)) => router.go(&Route::path_to_folder(&folder)),

                Some(Target::Link(_)) => {
                    router.go(&Route::path_to_folder(&view.folder_last_open()));
                }

                _ => {}
            },
            LOOKS_EVERY,
        )
        .ok()
    });

    on_cleanup(move || in_hand.let_go());
}

fn gone(in_hand: InHand) {
    let is_arriving = in_hand
        .hand
        .with_untracked(|hand| hand.held() == Some(&Held::Arrivals));

    if is_arriving {
        in_hand.let_go();
    } else {
        in_hand.is_away.set(true);
        in_hand.change(super::Hand::aim_at_nothing);
    }
}

fn land_what_was_done(in_hand: InHand) {
    let outcome = expect_link().outcome(in_hand.sent.into());

    Effect::new(move |_| {
        if outcome.get() == Outcome::Done
            && let Some(target) = in_hand.lands_on.try_update_value(Option::take).flatten()
        {
            in_hand.land(target);
        }
    });
}

fn over(in_hand: InHand, event: &DragEvent) {
    let arrives = brings_files(event);

    if arrives
        && in_hand
            .hand
            .with_untracked(|hand| hand.held() != Some(&Held::Arrivals))
    {
        in_hand.take(Held::Arrivals);
    }

    let held = in_hand.hand.with_untracked(|hand| hand.held().cloned());

    let Some(held) = held.filter(|held| !matches!(held, Held::Queued { .. })) else {
        return;
    };

    event.prevent_default();
    in_hand.point_at(Pointer {
        x: event.client_x(),
        y: event.client_y(),
        is_a_finger: false,
    });
    in_hand.aim(target_under(event, in_hand.page.get_untracked()).as_ref());

    if let Some(brought) = event.data_transfer() {
        brought.set_drop_effect(match (in_hand.takes(), held) {
            (false, _) => "none",
            (true, Held::Arrivals) => "copy",
            (true, _) => "move",
        });
    }
}

fn listen(in_hand: InHand) {
    let desk = expect_context::<UploadDesk>();
    let view = expect_context::<FilesView>();
    let controls = expect_context::<Controls>();

    let lets_go_unheld = move |buttons: u16| {
        let is_left_over = buttons == 0
            && in_hand
                .hand
                .with_untracked(|hand| matches!(hand.held(), Some(Held::Items { .. })));

        if is_left_over {
            in_hand.let_go();
        }
    };

    let listeners = [
        window_event_listener(ev::dragenter, move |event| over(in_hand, &event)),
        window_event_listener(ev::dragover, move |event| over(in_hand, &event)),
        window_event_listener(ev::dragleave, move |event| {
            if event.related_target().is_none() {
                gone(in_hand);
            }
        }),
        window_event_listener(ev::dragend, move |_| in_hand.let_go()),
        window_event_listener(ev::drop, move |event| {
            let is_ours = brings_files(&event)
                || in_hand
                    .hand
                    .with_untracked(|hand| matches!(hand.held(), Some(Held::Items { .. })));

            if !is_ours {
                return;
            }

            event.prevent_default();

            let target = target_under(&event, in_hand.page.get_untracked());
            let deed = target.as_ref().and_then(|target| in_hand.let_fall(target));

            if let Some(deed) = deed {
                in_hand.carry_out(deed, |folder| upload(&event, folder, desk), view, controls);
            }

            in_hand.let_go();
        }),
        window_event_listener(ev::mousemove, move |event| lets_go_unheld(event.buttons())),
        window_event_listener(ev::pointerdown, move |_| lets_go_unheld(0)),
        window_event_listener(ev::keydown, move |event| {
            if event.key() == "Escape" {
                in_hand.let_go();
            }
        }),
    ];

    on_cleanup(move || {
        for listener in listeners {
            listener.remove();
        }
    });
}
