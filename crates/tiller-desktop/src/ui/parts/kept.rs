use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyElement, Context, Entity, Pixels, Render, Size, StyleRefinement, Subscription, Window, div,
    prelude::*,
};

pub struct Kept<V> {
    view: Entity<V>,
    measured: Rc<Cell<Option<Measured>>>,
    _changes: Subscription,
}

#[derive(Clone, Copy, PartialEq)]
struct Measured {
    height: Pixels,
    in_a_window_of: Size<Pixels>,
}

impl<V: Render> Kept<V> {
    pub fn new<P: 'static>(view: Entity<V>, cx: &mut Context<P>) -> Self {
        let measured = Rc::new(Cell::new(None));
        let outdated = Rc::clone(&measured);

        Self {
            _changes: cx.observe(&view, move |_, _, _| outdated.set(None)),
            view,
            measured,
        }
    }

    pub fn inside<P: 'static>(view: Entity<V>, cx: &mut Context<P>) -> Self {
        cx.observe(&view, |_, _, cx| cx.notify()).detach();

        Self::new(view, cx)
    }

    pub fn show(&self, window: &Window) -> AnyElement {
        let in_a_window_of = window.viewport_size();
        let known = self
            .measured
            .get()
            .filter(|measured| measured.in_a_window_of == in_a_window_of);

        if let Some(Measured { height, .. }) = known {
            return self
                .view
                .clone()
                .cached(StyleRefinement::default().w_full().h(height))
                .into_any_element();
        }

        let measured = Rc::clone(&self.measured);

        div()
            .w_full()
            .on_children_prepainted(move |bounds, _, _| {
                measured.set(bounds.first().map(|bounds| Measured {
                    height: bounds.size.height,
                    in_a_window_of,
                }));
            })
            .child(self.view.clone())
            .into_any_element()
    }

    pub fn view(&self) -> &Entity<V> {
        &self.view
    }
}
