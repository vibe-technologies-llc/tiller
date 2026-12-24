use gpui::{
    AnyElement, App, Bounds, CursorStyle, Decorations, Div, HitboxBehavior, IntoElement,
    MouseButton, MouseDownEvent, Pixels, Point, ResizeEdge, SharedString, Size, Tiling, Window,
    canvas, div, prelude::*, px,
};

use crate::ui::{
    keys::CloseWindow,
    parts::{button::Button, icon::Icon},
    skin::Skin,
};

const EDGE: Pixels = px(6.0);
const CORNER: Pixels = px(20.0);
const STRIP: Pixels = px(36.0);

pub fn frame(title: &str, content: AnyElement, window: &mut Window, cx: &App) -> Div {
    let Decorations::Client { tiling } = window.window_decorations() else {
        return div().size_full().child(content);
    };
    let skin = Skin::of(cx);
    let held = if window.is_maximized() || window.is_fullscreen() {
        Tiling::tiled()
    } else {
        tiling
    };
    let radius = |is_square: bool| px(if is_square { 0.0 } else { 8.0 });

    window.set_client_inset(px(0.0));

    div()
        .size_full()
        .relative()
        .flex()
        .flex_col()
        .overflow_hidden()
        .border_1()
        .border_color(skin.border)
        .rounded_tl(radius(held.top || held.left))
        .rounded_tr(radius(held.top || held.right))
        .bg(skin.panel)
        .child(strip(title.to_owned().into(), window, skin))
        .child(div().flex_1().min_h_0().child(content))
        .child(edges(held))
}

fn strip(title: SharedString, window: &Window, skin: Skin) -> Div {
    let offered = window.window_controls();
    let (zoom, zoom_icon) = if window.is_maximized() {
        ("Restore", Icon::Restore)
    } else {
        ("Maximise", Icon::Maximise)
    };

    div()
        .flex()
        .flex_none()
        .items_center()
        .h(STRIP)
        .pl(px(20.0))
        .border_b_1()
        .border_color(skin.border)
        .text_size(px(13.0))
        .text_color(skin.muted)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .child(div().min_w_0().truncate().child(title))
                .on_mouse_down(MouseButton::Left, |event: &MouseDownEvent, window, _| {
                    if event.click_count == 1 {
                        window.start_window_move();
                    } else {
                        window.zoom_window();
                    }
                })
                .on_mouse_down(MouseButton::Right, |event: &MouseDownEvent, window, _| {
                    window.show_window_menu(event.position);
                }),
        )
        .when(offered.minimize, |strip| {
            strip.child(
                Button::icon_only("minimise", "Minimise", Icon::Minus)
                    .on_press(|window, _| window.minimize_window()),
            )
        })
        .when(offered.maximize, |strip| {
            strip.child(
                Button::icon_only("zoom", zoom, zoom_icon)
                    .on_press(|window, _| window.zoom_window()),
            )
        })
        .child(
            Button::icon_only("close", "Close", Icon::Close)
                .on_press(|window, cx| window.dispatch_action(Box::new(CloseWindow), cx)),
        )
}

fn edges(held: Tiling) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            sides(bounds, held).map(|(edge, side)| {
                (
                    edge,
                    window.insert_hitbox(side, HitboxBehavior::BlockMouseExceptScroll),
                )
            })
        },
        |_, sides, window, _| {
            for (edge, hitbox) in &sides {
                window.set_cursor_style(cursor(*edge), hitbox);
            }

            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if !phase.bubble() || event.button != MouseButton::Left {
                    return;
                }

                let grabbed = sides.iter().find(|(_, hitbox)| hitbox.is_hovered(window));

                if let Some((edge, _)) = grabbed {
                    window.start_window_resize(*edge);
                    cx.stop_propagation();
                }
            });
        },
    )
    .absolute()
    .size_full()
}

fn sides(bounds: Bounds<Pixels>, held: Tiling) -> [(ResizeEdge, Bounds<Pixels>); 8] {
    let (left, top) = (bounds.left(), bounds.top());
    let (right, bottom) = (bounds.right(), bounds.bottom());
    let (width, height) = (bounds.size.width, bounds.size.height);

    let side = |is_held: bool, x: Pixels, y: Pixels, wide: Pixels, high: Pixels| Bounds {
        origin: Point { x, y },
        size: if is_held {
            Size::default()
        } else {
            Size {
                width: wide,
                height: high,
            }
        },
    };
    let corner = |is_held, x, y| side(is_held, x, y, EDGE * 2.0, EDGE * 2.0);
    let (across, down) = (width - CORNER * 2.0, height - CORNER * 2.0);
    let far = |end: Pixels| end - EDGE * 2.0;

    [
        (
            ResizeEdge::Top,
            side(held.top, left + CORNER, top, across, EDGE / 2.0),
        ),
        (
            ResizeEdge::Bottom,
            side(held.bottom, left + CORNER, bottom - EDGE, across, EDGE),
        ),
        (
            ResizeEdge::Left,
            side(held.left, left, top + CORNER, EDGE, down),
        ),
        (
            ResizeEdge::Right,
            side(
                held.right,
                right - EDGE / 2.0,
                top + CORNER,
                EDGE / 2.0,
                down,
            ),
        ),
        (
            ResizeEdge::TopLeft,
            corner(held.top || held.left, left, top),
        ),
        (
            ResizeEdge::TopRight,
            side(held.top || held.right, right - EDGE, top, EDGE, EDGE),
        ),
        (
            ResizeEdge::BottomLeft,
            corner(held.bottom || held.left, left, far(bottom)),
        ),
        (
            ResizeEdge::BottomRight,
            corner(held.bottom || held.right, far(right), far(bottom)),
        ),
    ]
}

fn cursor(edge: ResizeEdge) -> CursorStyle {
    match edge {
        ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
        ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
        ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
        ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
    }
}
