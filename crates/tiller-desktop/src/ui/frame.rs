use gpui::{
    AnyElement, App, Bounds, BoxShadow, Corners, CursorStyle, Decorations, Div, HitboxBehavior,
    IntoElement, MouseButton, MouseDownEvent, Pixels, Point, ResizeEdge, SharedString, Size,
    Tiling, Window, black, canvas, div, prelude::*, px,
};

use crate::ui::{
    keys::CloseWindow,
    parts::{button::Button, icon::Icon},
    skin::Skin,
};

const SHADOW: Pixels = px(12.0);
const SHADOW_DROP: Pixels = px(2.0);
const SHADOW_INK: f32 = 0.45;
const RADIUS: Pixels = px(14.0);
const RIM: Pixels = px(1.0);
const INTO_THE_WINDOW: Pixels = px(4.0);
const CORNER: Pixels = px(24.0);
const STRIP: Pixels = px(48.0);

pub fn frame(content: AnyElement, window: &mut Window, cx: &App) -> Div {
    let Some(held) = held(window) else {
        return div().size_full().child(content);
    };
    let skin = Skin::of(cx);
    let room = |is_held: bool| if is_held { px(0.0) } else { SHADOW };
    let rim = |is_held: bool| if is_held { px(0.0) } else { RIM };

    window.set_client_inset(SHADOW);

    div()
        .size_full()
        .relative()
        .pt(room(held.top))
        .pb(room(held.bottom))
        .pl(room(held.left))
        .pr(room(held.right))
        .child(
            div()
                .size_full()
                .relative()
                .overflow_hidden()
                .border_t(rim(held.top))
                .border_b(rim(held.bottom))
                .border_l(rim(held.left))
                .border_r(rim(held.right))
                .border_color(skin.border)
                .rounded_corners(rounded(held, RADIUS))
                .bg(skin.ground)
                .when(!held.is_tiled(), |inside| {
                    inside.shadow(vec![
                        BoxShadow::new(px(0.0), SHADOW_DROP, black().opacity(SHADOW_INK))
                            .blur_radius(SHADOW / 2.0),
                    ])
                })
                .child(content),
        )
        .child(edges(held))
}

pub fn is_ours(window: &Window) -> bool {
    held(window).is_some()
}

pub fn corners(window: &Window) -> Corners<Pixels> {
    held(window).map_or_else(Corners::default, |held| rounded(held, RADIUS - RIM))
}

fn held(window: &Window) -> Option<Tiling> {
    let Decorations::Client { tiling } = window.window_decorations() else {
        return None;
    };

    Some(if window.is_maximized() || window.is_fullscreen() {
        Tiling::tiled()
    } else {
        tiling
    })
}

fn rounded(held: Tiling, radius: Pixels) -> Corners<Pixels> {
    let corner = |is_square: bool| if is_square { px(0.0) } else { radius };

    Corners {
        top_left: corner(held.top || held.left),
        top_right: corner(held.top || held.right),
        bottom_right: corner(held.bottom || held.right),
        bottom_left: corner(held.bottom || held.left),
    }
}

pub trait RoundedAsTheWindow: Styled + Sized {
    fn rounded_corners(self, corners: Corners<Pixels>) -> Self {
        self.rounded_tl(corners.top_left)
            .rounded_tr(corners.top_right)
            .rounded_br(corners.bottom_right)
            .rounded_bl(corners.bottom_left)
    }
}

impl<S: Styled> RoundedAsTheWindow for S {}

pub fn holds_the_window(area: Div, window: &Window) -> Div {
    if !is_ours(window) {
        return area;
    }

    area.on_mouse_down(MouseButton::Left, |event: &MouseDownEvent, window, _| {
        if event.click_count == 1 {
            window.start_window_move();
        } else {
            window.zoom_window();
        }
    })
    .on_mouse_down(MouseButton::Right, |event: &MouseDownEvent, window, _| {
        window.show_window_menu(event.position);
    })
}

pub fn strip(title: SharedString, window: &Window, skin: Skin) -> Option<Div> {
    let controls = window_controls(window)?;
    let handle = div()
        .flex()
        .flex_1()
        .items_center()
        .min_w_0()
        .h_full()
        .pl(px(20.0))
        .child(div().min_w_0().truncate().child(title));

    Some(
        div()
            .flex()
            .flex_none()
            .items_center()
            .h(STRIP)
            .pr(px(10.0))
            .text_size(px(13.0))
            .text_color(skin.muted)
            .child(holds_the_window(handle, window))
            .child(controls),
    )
}

pub fn window_controls(window: &Window) -> Option<Div> {
    if !is_ours(window) {
        return None;
    }

    let offered = window.window_controls();
    let (zoom, zoom_icon) = if window.is_maximized() {
        ("Restore", Icon::Restore)
    } else {
        ("Maximise", Icon::Maximise)
    };

    Some(
        div()
            .debug_selector(|| "window-controls".to_owned())
            .flex()
            .flex_none()
            .items_center()
            .when(offered.minimize, |controls| {
                controls.child(
                    Button::icon_only("minimise", "Minimise", Icon::Minus)
                        .on_press(|window, _| window.minimize_window()),
                )
            })
            .when(offered.maximize, |controls| {
                controls.child(
                    Button::icon_only("zoom", zoom, zoom_icon)
                        .on_press(|window, _| window.zoom_window()),
                )
            })
            .child(
                Button::icon_only("close", "Close", Icon::Close)
                    .on_press(|window, cx| window.dispatch_action(Box::new(CloseWindow), cx)),
            ),
    )
}

fn edges(held: Tiling) -> impl IntoElement {
    div()
        .id("window-edges")
        .debug_selector(|| "window-edges".to_owned())
        .absolute()
        .inset_0()
        .child(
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
            .size_full(),
        )
}

fn sides(bounds: Bounds<Pixels>, held: Tiling) -> [(ResizeEdge, Bounds<Pixels>); 8] {
    let (left, top) = (bounds.left(), bounds.top());
    let (right, bottom) = (bounds.right(), bounds.bottom());
    let (width, height) = (bounds.size.width, bounds.size.height);
    let edge = SHADOW + INTO_THE_WINDOW;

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
    let corner = |is_held, x, y| side(is_held, x, y, CORNER, CORNER);
    let (across, down) = (width - CORNER * 2.0, height - CORNER * 2.0);

    [
        (
            ResizeEdge::Top,
            side(held.top, left + CORNER, top, across, edge),
        ),
        (
            ResizeEdge::Bottom,
            side(held.bottom, left + CORNER, bottom - edge, across, edge),
        ),
        (
            ResizeEdge::Left,
            side(held.left, left, top + CORNER, edge, down),
        ),
        (
            ResizeEdge::Right,
            side(held.right, right - edge, top + CORNER, edge, down),
        ),
        (
            ResizeEdge::TopLeft,
            corner(held.top || held.left, left, top),
        ),
        (
            ResizeEdge::TopRight,
            corner(held.top || held.right, right - CORNER, top),
        ),
        (
            ResizeEdge::BottomLeft,
            corner(held.bottom || held.left, left, bottom - CORNER),
        ),
        (
            ResizeEdge::BottomRight,
            corner(held.bottom || held.right, right - CORNER, bottom - CORNER),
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

#[cfg(test)]
mod tests {
    use gpui::{Context, Render, TestAppContext, point, size};

    use super::*;

    struct Framed {
        held: Tiling,
    }

    impl Render for Framed {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let room = |is_held: bool| if is_held { px(0.0) } else { SHADOW };

            div()
                .size_full()
                .relative()
                .pt(room(self.held.top))
                .pb(room(self.held.bottom))
                .pl(room(self.held.left))
                .pr(room(self.held.right))
                .child(div().size_full())
                .child(edges(self.held))
        }
    }

    #[gpui::test]
    fn edges_overlay_covers_the_full_surface_from_the_origin(cx: &mut TestAppContext) {
        let (_, mut window) = cx.add_window_view(|_, _| Framed {
            held: Tiling::default(),
        });

        for (width, height) in [(720.0, 560.0), (1440.0, 900.0)] {
            window.simulate_resize(size(px(width), px(height)));
            window.run_until_parked_with_frame();

            let overlay = window.debug_bounds("window-edges").unwrap();

            assert_eq!(overlay.origin, point(px(0.0), px(0.0)));
            assert_eq!(overlay.size, size(px(width), px(height)));
        }
    }

    #[test]
    fn corners_and_sides_cover_the_visible_frame_without_overlapping() {
        let apex = f32::from(SHADOW) + f32::from(RADIUS) * (1.0 - std::f32::consts::FRAC_1_SQRT_2);

        for (width, height) in [(720.0, 560.0), (1440.0, 900.0)] {
            let surface = Bounds::new(point(px(0.0), px(0.0)), size(px(width), px(height)));
            let boxes = sides(surface, Tiling::default());
            let find = |edge| boxes.iter().find(|(kind, _)| *kind == edge).unwrap().1;

            for (i, (_, a)) in boxes.iter().enumerate() {
                for (_, b) in &boxes[i + 1..] {
                    assert!(!a.intersects(b), "{a:?} overlapped {b:?}");
                }
            }

            assert!(find(ResizeEdge::Top).contains(&point(px(width / 2.0), SHADOW)));
            assert!(
                find(ResizeEdge::Bottom)
                    .contains(&point(px(width / 2.0), px(height) - SHADOW - px(1.0)))
            );
            assert!(find(ResizeEdge::Left).contains(&point(SHADOW, px(height / 2.0))));
            assert!(
                find(ResizeEdge::Right)
                    .contains(&point(px(width) - SHADOW - px(1.0), px(height / 2.0)))
            );

            assert!(find(ResizeEdge::TopLeft).contains(&point(px(apex), px(apex))));
            assert!(find(ResizeEdge::TopRight).contains(&point(px(width - apex), px(apex))));
            assert!(find(ResizeEdge::BottomLeft).contains(&point(px(apex), px(height - apex))));
            assert!(
                find(ResizeEdge::BottomRight).contains(&point(px(width - apex), px(height - apex)))
            );

            let stop_area = Bounds::new(
                point(px(width) - SHADOW - px(180.0), SHADOW + px(12.0)),
                size(px(96.0), px(40.0)),
            );
            let close_button = Bounds::new(
                point(px(width) - SHADOW - px(46.0), SHADOW + px(14.0)),
                size(px(36.0), px(36.0)),
            );
            let first_nav_center = point(SHADOW + px(104.0), SHADOW + px(105.0));
            let scrollbar_thumb_center = point(px(width) - SHADOW - px(6.0), px(height / 2.0));

            for (_, hitbox) in &boxes {
                assert!(!hitbox.intersects(&stop_area));
                assert!(!hitbox.intersects(&close_button));
                assert!(!hitbox.contains(&first_nav_center));
                assert!(!hitbox.contains(&scrollbar_thumb_center));
            }
        }
    }

    #[test]
    fn held_sides_and_their_corners_take_no_resize_presses() {
        let surface = Bounds::new(point(px(0.0), px(0.0)), size(px(1200.0), px(800.0)));

        for (_, hitbox) in sides(surface, Tiling::tiled()) {
            assert!(hitbox.is_empty());
        }

        let left_tiled = Tiling {
            left: true,
            ..Tiling::default()
        };
        let boxes = sides(surface, left_tiled);
        let is_empty = |edge| {
            boxes
                .iter()
                .find(|(kind, _)| *kind == edge)
                .unwrap()
                .1
                .is_empty()
        };

        assert!(is_empty(ResizeEdge::Left));
        assert!(is_empty(ResizeEdge::TopLeft));
        assert!(is_empty(ResizeEdge::BottomLeft));
        assert!(!is_empty(ResizeEdge::Right));
        assert!(!is_empty(ResizeEdge::Top));
        assert!(!is_empty(ResizeEdge::Bottom));
        assert!(!is_empty(ResizeEdge::TopRight));
        assert!(!is_empty(ResizeEdge::BottomRight));
    }
}
