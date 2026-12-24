use gpui::{
    Bounds, Context, Corners, DispatchPhase, Entity, FocusHandle, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, Rgba, Role,
    ScrollEvent, SharedString, Window, canvas, div, prelude::*, px,
};
use tiller_client::{
    Hue, Nudge, PaintedArea, Viewer, ViewerCamera, ViewerGrip, ViewerInks, ViewerScene, ViewerStep,
};

use super::{
    studio::{HasAStudio, Studio},
    viewing::Viewing,
};
use crate::ui::{
    parts::{sight::KeepsInSight as _, viewport::pixels},
    skin::Skin,
};

const TALLER_BY: f64 = 0.62;
const LOWEST: f64 = 300.0;
const HIGHEST: f64 = 600.0;
const WIDTH_BEFORE_IT_IS_MEASURED: f64 = 560.0;
const A_TURN_OF_THE_WHEEL: f64 = 0.002;
const FASTEST_TURN: f64 = 0.5;
const POINTER: i32 = 0;

pub struct ViewerPicture {
    viewing: Entity<Viewing>,
    studio: Studio,
    area: Bounds<Pixels>,
    pixels_for_one: f64,
    grip: ViewerGrip,
    says: SharedString,
    keys: SharedString,
    focus: FocusHandle,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl HasAStudio for ViewerPicture {
    fn studio(&mut self) -> &mut Studio {
        &mut self.studio
    }
}

impl ViewerPicture {
    pub fn new(viewing: &Entity<Viewing>, cx: &mut Context<Self>) -> Self {
        cx.observe(viewing, |picture, _, cx| picture.look_again(cx))
            .detach();
        cx.on_release(|picture, cx| {
            for image in picture.studio.empty() {
                cx.drop_image(image, None);
            }
        })
        .detach();

        Self {
            viewing: viewing.clone(),
            studio: Studio::opened(cx.background_executor().now()),
            area: Bounds::default(),
            pixels_for_one: 1.0,
            grip: ViewerGrip::default(),
            says: SharedString::default(),
            keys: SharedString::default(),
            focus: cx.focus_handle().tab_stop(true),
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    pub fn say(&mut self, says: &str, keys: &str, cx: &mut Context<Self>) {
        if self.says != says || self.keys != keys {
            self.says = says.to_owned().into();
            self.keys = keys.to_owned().into();
            cx.notify();
        }
    }

    #[cfg(test)]
    pub fn is_hung(&self) -> bool {
        self.studio.hung().is_some()
    }

    fn room(&self) -> PaintedArea {
        let width = match f64::from(self.area.size.width) {
            width if width >= 1.0 => width,
            _ => WIDTH_BEFORE_IT_IS_MEASURED,
        };

        PaintedArea {
            width,
            height: (width * TALLER_BY).clamp(LOWEST, HIGHEST).round(),
        }
    }

    fn look_again(&mut self, cx: &mut Context<Self>) {
        let scene = self.scene(cx);

        self.studio.put_up(scene, cx);
    }

    fn scene(&self, cx: &Context<Self>) -> Option<ViewerScene> {
        let is_measured = self.area.size.width >= px(1.0);
        let viewer = self.viewing.read(cx).viewer();

        is_measured
            .then(|| viewer.scene(inks_on(Skin::of(cx)), self.room(), self.pixels_for_one))
            .flatten()
    }

    fn measured(&mut self, area: Bounds<Pixels>, pixels_for_one: f64, cx: &mut Context<Self>) {
        let is_another_size = self.area.size.width != area.size.width;

        self.area = area;
        self.pixels_for_one = pixels_for_one;

        if is_another_size {
            cx.notify();
        }

        self.look_again(cx);
    }

    fn inside(&self, at: Point<Pixels>) -> [f64; 2] {
        let inside = at - self.area.origin;

        [inside.x, inside.y].map(f64::from)
    }

    fn look_from(&self, camera: ViewerCamera, cx: &mut Context<Self>) {
        self.viewing.update(cx, |viewing, cx| {
            viewing.change(|viewer| viewer.look_from(camera), cx);
        });
    }

    fn take(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.grip.take(POINTER, self.inside(event.position));
    }

    fn move_on(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(button) = event.pressed_button else {
            self.let_go(cx);
            return;
        };

        let camera = self.viewing.read(cx).viewer().camera();
        let is_aside = event.modifiers.shift || button != MouseButton::Left;
        let was_dragging = self.grip.is_dragging();

        let (to, area) = (self.inside(event.position), self.room());

        let moved = self.grip.move_on(POINTER, to, is_aside, camera, area);

        if let Some(camera) = moved {
            self.look_from(camera, cx);
        }

        if self.grip.is_dragging() != was_dragging {
            cx.notify();
        }
    }

    fn let_go(&mut self, cx: &mut Context<Self>) {
        let was_dragging = self.grip.is_dragging();

        self.grip.let_go(POINTER);

        if was_dragging {
            cx.notify();
        }
    }

    fn roll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !event.modifiers.secondary(cx) {
            return;
        }

        cx.stop_propagation();

        let rolled = event.delta.pixel_delta(window.line_height()).y;
        let times = (f64::from(rolled) * A_TURN_OF_THE_WHEEL)
            .clamp(-FASTEST_TURN, FASTEST_TURN)
            .exp();
        let (at, area) = (self.inside(event.position), self.room());
        let camera = self.viewing.read(cx).viewer().camera();

        self.look_from(camera.closer_to(times, at, area), cx);
    }

    fn press_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let has_a_modifier =
            event.keystroke.modifiers.secondary(cx) || event.keystroke.modifiers.alt;
        let Some(step) = step_by(&event.keystroke.key).filter(|_| !has_a_modifier) else {
            return;
        };

        cx.stop_propagation();
        self.viewing.update(cx, |viewing, cx| {
            viewing.change(|viewer| viewer.step(step), cx);
        });
    }

    fn follow_the_pointer(picture: &Entity<Self>, window: &mut Window) {
        let moved = picture.clone();

        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble {
                moved.update(cx, |picture, cx| picture.move_on(event, cx));
            }
        });

        let released = picture.clone();

        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble {
                released.update(cx, Self::let_go);
            }
        });
    }

    fn drawing(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let hung = self.studio.hung();
        let picture = cx.entity();
        let measured = picture.downgrade();

        canvas(
            move |bounds, window, cx| {
                window.defer(cx, move |window, cx| {
                    let pixels_for_one = f64::from(window.scale_factor());
                    let _the_picture_may_be_gone = measured.update(cx, |picture, cx| {
                        picture.measured(bounds, pixels_for_one, cx);
                    });
                });
            },
            move |area, (), window, _| {
                Self::follow_the_pointer(&picture, window);

                if let Some(image) = hung {
                    let _without_a_picture_the_words_remain =
                        window.paint_image(area, area, Corners::default(), image, 0, false);
                }
            },
        )
        .absolute()
        .size_full()
    }
}

fn step_by(key: &str) -> Option<ViewerStep> {
    Some(match key {
        "left" => ViewerStep::Aside(Nudge::Left),
        "right" => ViewerStep::Aside(Nudge::Right),
        "up" => ViewerStep::Aside(Nudge::Higher),
        "down" => ViewerStep::Aside(Nudge::Lower),
        "+" | "=" => ViewerStep::Closer,
        "-" => ViewerStep::Farther,
        "home" | "0" => ViewerStep::Whole,
        "pageup" => ViewerStep::LayerUp,
        "pagedown" => ViewerStep::LayerDown,
        _ => return None,
    })
}

fn inks_on(skin: Skin) -> ViewerInks {
    let [paper, border, muted, text] = [skin.panel, skin.border, skin.muted, skin.text].map(hue);

    ViewerInks::on(paper, border, muted, text)
}

fn hue(colour: Rgba) -> Hue {
    Hue(u32::from(colour) >> 8)
}

impl Render for ViewerPicture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        self.look_again(cx);

        for image in self.studio.clear_away() {
            cx.defer(move |cx| cx.drop_image(image, None));
        }

        let skin = Skin::of(cx);
        let height = self.room().height;
        let is_dragging = self.grip.is_dragging();

        div()
            .id("toolpaths")
            .debug_selector(|| "toolpaths".to_owned())
            .keeps_in_sight(&self.focus)
            .role(Role::Image)
            .aria_label(format!("{}. {}", Viewer::PICTURE, self.keys))
            .aria_description(self.says.clone())
            .relative()
            .w_full()
            .h(pixels(height))
            .rounded(px(4.0))
            .bg(skin.panel)
            .map(|area| {
                if is_dragging {
                    area.cursor_grabbing()
                } else {
                    area.cursor_grab()
                }
            })
            .focus_visible(|area| skin.ring(area))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::take))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::take))
            .on_scroll(cx.listener(Self::roll))
            .on_key_down(cx.listener(Self::press_key))
            .child(self.drawing(cx))
    }
}

#[cfg(test)]
mod tests {
    use tiller_client::PAINTED_HUES;
    use tiller_theme::{BUILT_IN, Colour};

    use super::*;

    const SEEN_WELL: f64 = 3.0;

    #[test]
    fn every_colour_of_the_toolpaths_is_seen_on_every_built_in_theme() {
        for theme in BUILT_IN {
            let theme = theme.theme();

            for hue in PAINTED_HUES.into_iter().flatten() {
                let contrast = Colour::hex(hue.0).contrast(theme.palette.panel);

                assert!(contrast >= SEEN_WELL, "{hue:?} on {}", theme.name);
            }
        }
    }

    #[test]
    fn keys_move_the_picture_and_the_others_stay_with_the_page() {
        assert_eq!(step_by("left"), Some(ViewerStep::Aside(Nudge::Left)));
        assert_eq!(step_by("pageup"), Some(ViewerStep::LayerUp));
        assert_eq!(step_by("tab"), None);
        assert_eq!(step_by("escape"), None);
    }
}
