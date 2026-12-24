use std::panic;

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, FocusHandle, Global, GlobalElementId,
    InspectorElementId, InteractiveElement, IntoElement, LayoutId, ParentElement, Pixels,
    ScrollHandle, Styled as _, Window, canvas, point, px,
};

const ROOM: Pixels = px(8.0);
const LEAST_LEFT_ABOVE_A_COVER: Pixels = px(60.0);

#[derive(Default)]
struct Sight {
    focused: Option<FocusHandle>,
    is_sought: bool,
    found: Option<Found>,
    covers: Vec<Bounds<Pixels>>,
    #[cfg(test)]
    seen: Option<Bounds<Pixels>>,
}

impl Global for Sight {}

struct Found {
    control: Bounds<Pixels>,
    areas: Vec<ScrollHandle>,
}

pub fn follow_the_focus(window: &Window, cx: &mut App) {
    let focused = window.focused(cx);
    let is_by_keyboard = window.last_input_was_keyboard();
    let sight = cx.default_global::<Sight>();

    sight.covers.clear();

    if sight.focused != focused {
        sight.is_sought = is_by_keyboard && focused.is_some();
        sight.focused = focused;
    }
}

pub fn stays_where_it_is(focus: &FocusHandle, cx: &mut App) {
    let sight = cx.default_global::<Sight>();

    sight.focused = Some(focus.clone());
    sight.is_sought = false;
}

pub trait KeepsInSight: InteractiveElement + ParentElement + Sized {
    fn keeps_in_sight(self, focus: &FocusHandle) -> Self {
        self.track_focus(focus).child(tells_where_it_is(focus))
    }
}

impl<E: InteractiveElement + ParentElement> KeepsInSight for E {}

fn tells_where_it_is(focus: &FocusHandle) -> impl IntoElement + use<> {
    let focus = focus.clone();

    canvas(
        move |bounds, window, cx| {
            if !focus.is_focused(window) {
                return;
            }

            let sight = cx.default_global::<Sight>();

            #[cfg(test)]
            {
                sight.seen = Some(bounds);
            }

            if !sight.is_sought {
                return;
            }

            sight.is_sought = false;
            sight.found = Some(Found {
                control: bounds,
                areas: Vec::new(),
            });
            window.defer(cx, bring_into_sight);
        },
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

pub fn a_stop(id: impl Into<ElementId>, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state(id.into(), cx, |_, cx| cx.focus_handle().tab_stop(true))
        .read(cx)
        .clone()
}

pub fn covers_what_is_below() -> impl IntoElement {
    canvas(
        |bounds, _, cx| cx.default_global::<Sight>().covers.push(bounds),
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn bring_into_sight(window: &mut Window, cx: &mut App) {
    let sight = cx.default_global::<Sight>();
    let Some(Found { mut control, areas }) = sight.found.take() else {
        return;
    };
    let mut has_moved = false;

    for area in areas {
        let view = uncovered(area.bounds(), control, &sight.covers);
        let before = area.offset();
        let lowest = -area.max_offset().y;

        let after = (before.y + shift(control, view)).clamp(lowest.min(px(0.0)), px(0.0));

        area.set_offset(point(before.x, after));
        control.origin.y += after - before.y;
        control = control.intersect(&view);
        has_moved |= after != before.y;
    }

    if has_moved {
        window.refresh();
    }
}

fn uncovered(
    view: Bounds<Pixels>,
    control: Bounds<Pixels>,
    covers: &[Bounds<Pixels>],
) -> Bounds<Pixels> {
    let bottom = covers
        .iter()
        .filter(|cover| cover.left() < control.right() && control.left() < cover.right())
        .filter(|cover| cover.top() >= view.top() + LEAST_LEFT_ABOVE_A_COVER)
        .fold(view.bottom(), |bottom, cover| bottom.min(cover.top()));

    Bounds::from_corners(view.origin, point(view.right(), bottom))
}

fn shift(control: Bounds<Pixels>, view: Bounds<Pixels>) -> Pixels {
    let (top, bottom) = (control.top() - ROOM, control.bottom() + ROOM);

    let is_within = top >= view.top() && bottom <= view.bottom();
    let fills_the_view = top <= view.top() && bottom >= view.bottom();

    if is_within || fills_the_view {
        px(0.0)
    } else if top < view.top() || bottom - top > view.size.height {
        view.top() - top
    } else {
        view.bottom() - bottom
    }
}

pub struct ScrollsToTheFocus {
    scroll: ScrollHandle,
    child: AnyElement,
}

impl ScrollsToTheFocus {
    pub fn new(scroll: &ScrollHandle, child: impl IntoElement) -> Self {
        Self {
            scroll: scroll.clone(),
            child: child.into_any_element(),
        }
    }
}

impl Element for ScrollsToTheFocus {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let was_found_before = cx.default_global::<Sight>().found.is_some();

        self.child.prepaint(window, cx);

        if !was_found_before && let Some(found) = &mut cx.default_global::<Sight>().found {
            found.areas.push(self.scroll.clone());
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

#[cfg(test)]
pub fn last_seen(cx: &mut App) -> Option<Bounds<Pixels>> {
    cx.default_global::<Sight>().seen.take()
}

#[cfg(test)]
mod tests {
    use gpui::size;

    use super::*;

    fn band(top: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(0.0), px(top)), size(px(100.0), px(height)))
    }

    #[test]
    fn a_control_is_moved_no_further_than_shows_it_with_room() {
        let view = band(100.0, 400.0);

        assert_eq!(shift(band(200.0, 36.0), view), px(0.0));
        assert_eq!(shift(band(600.0, 36.0), view), px(-144.0));
        assert_eq!(shift(band(40.0, 36.0), view), px(68.0));
    }

    #[test]
    fn what_is_higher_than_the_view_shows_its_upper_edge_and_what_fills_it_stays() {
        let view = band(100.0, 400.0);

        assert_eq!(shift(band(300.0, 900.0), view), px(-192.0));
        assert_eq!(shift(band(-700.0, 900.0), view), px(808.0));
        assert_eq!(shift(band(-200.0, 900.0), view), px(0.0));
    }

    #[test]
    fn a_cover_cuts_the_view_only_where_it_lies_over_the_control() {
        let view = band(0.0, 500.0);
        let control = band(450.0, 36.0);
        let beside = Bounds::new(point(px(200.0), px(400.0)), size(px(50.0), px(100.0)));

        assert_eq!(
            uncovered(view, control, &[band(400.0, 80.0)]),
            band(0.0, 400.0)
        );
        assert_eq!(uncovered(view, control, &[beside]), view);
        assert_eq!(uncovered(view, control, &[band(10.0, 500.0)]), view);
    }
}
