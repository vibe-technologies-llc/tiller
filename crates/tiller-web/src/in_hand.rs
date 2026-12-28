mod arrivals;
mod carrying;
mod hand;
mod label;

use std::time::Duration;

use leptos::{html, prelude::*};
use tiller_client::{Action, DropWords, FilePath, Page};
use web_sys::DataTransfer;

use self::hand::Hand;
pub use self::{
    carrying::Carrying,
    hand::{Deed, Held, Mark, Target},
};
use crate::{
    browser::{uptime, wake_after},
    controls::Controls,
    link::{Link, Sent},
    pages::FilesView,
};

const LANDING_IS_SHOWN: Duration = Duration::from_millis(1400);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pointer {
    pub x: i32,
    pub y: i32,
    pub is_a_finger: bool,
}

#[derive(Clone, Copy)]
pub struct InHand {
    link: Link,
    hand: RwSignal<Hand>,
    pointer: RwSignal<Pointer>,
    is_away: RwSignal<bool>,
    landed: RwSignal<Option<Target>>,
    page: RwSignal<Option<FilePath>>,
    sent: RwSignal<Option<Sent>>,
    lands_on: StoredValue<Option<Target>>,
    nothing_to_show: NodeRef<html::Span>,
}

impl InHand {
    pub fn new(link: Link) -> Self {
        Self {
            link,
            hand: RwSignal::default(),
            pointer: RwSignal::default(),
            is_away: RwSignal::new(false),
            landed: RwSignal::new(None),
            page: RwSignal::new(None),
            sent: RwSignal::new(None),
            lands_on: StoredValue::new(None),
            nothing_to_show: NodeRef::new(),
        }
    }

    pub fn takes_arrivals_into(self, folder: Option<FilePath>) {
        if self.page.get_untracked() != folder {
            self.page.set(folder);
        }
    }

    fn change<T>(self, change: impl FnOnce(&mut Hand) -> T) -> T {
        let before = self.hand.get_untracked();
        let mut hand = before.clone();

        let result = change(&mut hand);

        if hand != before {
            self.hand.set(hand);
        }

        result
    }

    pub fn take(self, held: Held) {
        self.is_away.set(false);
        self.change(|hand| hand.take(held));
    }

    pub fn let_go(self) {
        self.change(Hand::let_go);
    }

    pub fn point_at(self, pointer: Pointer) {
        if self.pointer.get_untracked() != pointer {
            self.pointer.set(pointer);
        }
    }

    pub fn carry_a_row(self, name: &str, says: DropWords) {
        let held = Held::Queued {
            name: name.to_owned(),
        };

        self.change(|hand| {
            if hand.held() != Some(&held) {
                hand.take(held);
            }

            hand.tell(says);
        });
    }

    pub fn put_the_row_down(self) {
        self.change(|hand| {
            if matches!(hand.held(), Some(Held::Queued { .. })) {
                hand.let_go();
            }
        });
    }

    pub fn holds_item(self, path: &FilePath) -> bool {
        self.hand.with(
            |hand| matches!(hand.held(), Some(Held::Items { items, .. }) if items.contains(path)),
        )
    }

    pub fn aim(self, target: Option<&Target>) {
        self.is_away.set(false);
        self.change(|hand| match target {
            Some(target) => self
                .link
                .read(|session| hand.aim(session, target, uptime())),
            None => hand.aim_at_nothing(),
        });
    }

    pub fn takes(self) -> bool {
        self.hand
            .with_untracked(|hand| hand.says().is_some_and(|says| !says.is_refused))
    }

    pub fn mark(self, target: &Target) -> Option<&'static str> {
        if self.landed.read().as_ref() == Some(target) {
            return Some("landed");
        }

        self.hand
            .with(|hand| self.link.read(|session| hand.mark(session, target)))
            .map(Mark::name)
    }

    pub fn let_fall(self, target: &Target) -> Option<Deed> {
        self.change(|hand| self.link.read(|session| hand.let_fall(session, target)))
    }

    pub fn carry_out(
        self,
        deed: Deed,
        upload: impl FnOnce(&FilePath),
        view: FilesView,
        controls: Controls,
    ) {
        match deed {
            Deed::Move { items, into } => view.drop_into(items, into, self.link),

            Deed::Queue(items) => self.press(
                &DropWords::queue(&items),
                Target::Link(Page::Queue),
                controls,
            ),

            Deed::Upload(folder) => {
                upload(&folder);
                self.land(Target::Folder(folder));
            }
        }
    }

    pub fn hide_the_browsers_picture(self, brought: &DataTransfer) {
        if let Some(nothing) = self.nothing_to_show.get_untracked() {
            brought.set_drag_image(&nothing, 0, 0);
        }
    }

    pub fn press(self, action: &Action, lands_on: Target, controls: Controls) {
        self.lands_on.set_value(Some(lands_on));
        controls.press(action, self.sent);
    }

    pub fn land(self, target: Target) {
        self.landed.set(Some(target.clone()));

        wake_after(LANDING_IS_SHOWN, move || {
            if self
                .landed
                .try_get_untracked()
                .is_some_and(|landed| landed.as_ref() == Some(&target))
            {
                self.landed.set(None);
            }
        });
    }
}

#[cfg(test)]
mod tests;
