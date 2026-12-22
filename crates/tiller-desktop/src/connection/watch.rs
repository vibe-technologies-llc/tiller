use std::{
    cell::{Ref, RefCell},
    rc::Rc,
};

use gpui::{Context, Entity, Subscription};
use tiller_client::Session;

use crate::connection::{Connection, Feed, Heard};

pub struct Watch<T> {
    value: Rc<RefCell<T>>,
    _following: Subscription,
}

impl<T: PartialEq + 'static> Watch<T> {
    pub fn new<V: 'static>(
        connection: &Entity<Connection>,
        feed: Feed,
        cx: &mut Context<V>,
        look: impl Fn(&Session) -> T + 'static,
    ) -> Self {
        let value = Rc::new(RefCell::new(connection.read(cx).read(&look)));
        let kept = Rc::clone(&value);

        let following = cx.subscribe(connection, move |_, connection, Heard(changes), cx| {
            if !feed.is_touched_by(changes) {
                return;
            }

            let current = connection.read(cx).read(&look);

            if *kept.borrow() != current {
                kept.replace(current);
                cx.notify();
            }
        });

        Self {
            value,
            _following: following,
        }
    }

    pub fn get(&self) -> Ref<'_, T> {
        self.value.borrow()
    }
}
