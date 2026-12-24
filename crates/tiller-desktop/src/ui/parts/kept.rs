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
    width: Pixels,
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
            .filter(|known| known.in_a_window_of == in_a_window_of);

        let shown = if let Some(known) = known {
            let style = StyleRefinement::default().w_full().h(known.height);

            self.view.clone().cached(style).into_any_element()
        } else {
            self.view.clone().into_any_element()
        };

        let (measured, view) = (Rc::clone(&self.measured), self.view.downgrade());

        div()
            .w_full()
            .on_children_prepainted(move |bounds, window, cx| {
                let [across, shown] = bounds[..] else {
                    return;
                };
                let width = across.size.width;

                match known {
                    None => measured.set(Some(Measured {
                        height: shown.size.height,
                        width,
                        in_a_window_of,
                    })),

                    Some(known) if known.width != width => {
                        let view = view.clone();

                        window.defer(cx, move |_, cx| {
                            let _the_view_may_be_gone = view.update(cx, |_, cx| cx.notify());
                        });
                    }

                    Some(_) => {}
                }
            })
            .child(div().w_full())
            .child(shown)
            .into_any_element()
    }

    pub fn view(&self) -> &Entity<V> {
        &self.view
    }
}
