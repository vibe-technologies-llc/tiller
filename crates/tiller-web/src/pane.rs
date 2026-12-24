use leptos::{html, prelude::*};
use tiller_client::InSight;
use web_sys::Element;

#[derive(Clone, Copy)]
pub struct Pane {
    pub node: NodeRef<html::Main>,
    scrolled_to: RwSignal<i32>,
}

impl Pane {
    pub fn new() -> Self {
        Self {
            node: NodeRef::new(),
            scrolled_to: RwSignal::new(0),
        }
    }

    pub fn was_scrolled(self) {
        if let Some(node) = self.node.get_untracked() {
            self.scrolled_to.set(node.scroll_top());
        }
    }

    pub fn follow_the_scrolling(self) {
        self.scrolled_to.track();
    }

    pub fn last_place(self) -> i32 {
        self.scrolled_to.get_untracked()
    }

    pub fn scroll_to(self, place: i32) {
        if let Some(node) = self.node.get_untracked() {
            node.set_scroll_top(place);
        }
    }

    pub fn bring_into_sight(self, list: &Element, row: f64, index: usize) {
        let sight = self.sight_of(list, row);

        if let Some(above) = sight.above_to_show(index)
            && let Some(node) = self.node.get_untracked()
        {
            #[allow(clippy::cast_possible_truncation)]
            node.set_scroll_top(node.scroll_top() + (above - sight.above).round() as i32);
        }
    }

    pub fn take_the_focus(self) {
        if let Some(node) = self.node.get_untracked() {
            let _it_is_only_focus = node.focus();
        }
    }

    pub fn sight_of(self, list: &Element, row: f64) -> InSight {
        let Some(node) = self.node.get_untracked() else {
            return InSight::default();
        };

        InSight {
            row,
            above: node.get_bounding_client_rect().top() - list.get_bounding_client_rect().top(),
            height: f64::from(node.client_height()),
        }
    }
}
