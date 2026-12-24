use gpui::{Context, IntoElement, Pixels, canvas, prelude::*};

pub fn follow_the_width<V: 'static>(
    follow: fn(&mut V, Pixels, &mut Context<V>),
    cx: &Context<V>,
) -> impl IntoElement + use<V> {
    let view = cx.weak_entity();

    canvas(
        move |bounds, window, cx| {
            window.defer(cx, move |_, cx| {
                let _the_view_may_be_gone =
                    view.update(cx, |view, cx| follow(view, bounds.size.width, cx));
            });
        },
        |_, (), _, _| {},
    )
    .absolute()
    .size_full()
}
