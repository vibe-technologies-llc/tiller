use gpui::{
    AnyElement, Context, Entity, IntoElement, Render, Window, div, prelude::*, px, relative,
};
use tiller_client::{Colouring, Scale, ShownViewer, Viewer, ViewerCamera, ViewerFace, ViewerStep};

use super::{
    legend::legend,
    nothing::{OnLoad, offered},
    picture::ViewerPicture,
    viewing::Viewing,
};
use crate::ui::{
    fonts::EvenFigures as _,
    parts::{
        button::{Button, Look},
        card::Card,
        choice::Choice,
        icon::Icon,
        slider::Slider,
        toggle::Toggle,
    },
    skin::Skin,
};

const TWO_COLUMNS_FROM: f32 = 1100.0;
const GAP: f32 = 20.0;
const ONE_LAYER: Scale = Scale {
    lowest: 1.0,
    highest: 1.0,
    step: 1.0,
    decimals: 0,
};

pub struct OpenFile {
    viewing: Entity<Viewing>,
    seen: Option<Seen>,
    picture: Entity<ViewerPicture>,
    slider: Entity<Slider>,
    on_load: OnLoad,
    #[cfg(test)]
    pub times_drawn: usize,
}

#[derive(Clone, PartialEq)]
struct Seen {
    shown: ShownViewer,
    layer: usize,
    layers: usize,
    face: ViewerFace,
    is_moved: bool,
    colouring: Colouring,
    shows_moves: bool,
}

impl Seen {
    fn of(viewing: &Viewing, cx: &gpui::App) -> Option<Self> {
        viewing.read(cx, |session, viewer| {
            let camera = viewer.camera();

            Some(Self {
                shown: ShownViewer::of(session, viewer)?,
                layer: viewer.layer(),
                layers: viewer.layers(),
                face: camera.face,
                is_moved: camera != camera.turned_back(),
                colouring: viewer.colouring(),
                shows_moves: viewer.shows_moves(),
            })
        })
    }
}

impl OpenFile {
    pub fn new(viewing: &Entity<Viewing>, on_load: OnLoad, cx: &mut Context<Self>) -> Self {
        cx.observe(viewing, |open, _, cx| open.look_again(cx))
            .detach();

        let going = viewing.clone();
        let go = move |place: f64, cx: &mut gpui::App| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let layer = (place - 1.0).max(0.0) as usize;

            going.update(cx, |viewing, cx| {
                viewing.change(|viewer| viewer.go_to(layer), cx);
            });
        };
        let released = go.clone();

        let slider = cx.new(|cx| {
            Slider::new(
                Viewer::LAYER,
                1.0,
                ONE_LAYER,
                "",
                move |place, _, cx| {
                    released(place, cx);
                    None
                },
                cx,
            )
            .without_a_head()
            .while_dragged(move |place, _, cx| go(place, cx))
        });

        let mut open = Self {
            viewing: viewing.clone(),
            seen: None,
            picture: cx.new(|cx| ViewerPicture::new(viewing, cx)),
            slider,
            on_load,
            #[cfg(test)]
            times_drawn: 0,
        };

        open.look_again(cx);
        open
    }

    #[cfg(test)]
    pub fn picture(&self) -> &Entity<ViewerPicture> {
        &self.picture
    }

    #[allow(clippy::cast_precision_loss)]
    fn look_again(&mut self, cx: &mut Context<Self>) {
        let seen = Seen::of(self.viewing.read(cx), cx);

        if self.seen == seen {
            return;
        }

        if let Some(seen) = &seen {
            let scale = Scale {
                highest: seen.layers as f64,
                ..ONE_LAYER
            };

            self.slider.update(cx, |slider, cx| {
                slider.stretch(scale, cx);
                slider.measure_in(format!("of {}", seen.layers), cx);
                slider.report((seen.layer + 1) as f64, cx);
            });
            self.picture.update(cx, |picture, cx| {
                picture.say(&seen.shown.in_words, seen.shown.keys, cx);
            });
        }

        self.seen = seen;
        cx.notify();
    }

    fn step(&self, id: &'static str, label: &'static str, icon: Icon, step: ViewerStep) -> Button {
        let viewing = self.viewing.clone();

        Button::icon_only(id, label, icon).on_press(move |_, cx| {
            viewing.update(cx, |viewing, cx| {
                viewing.change(|viewer| viewer.step(step), cx);
            });
        })
    }

    fn faces(&self, seen: &Seen) -> AnyElement {
        let chosen = ViewerFace::ALL
            .into_iter()
            .position(|known| known == seen.face)
            .unwrap_or_default();
        let (choosing, turning) = (self.viewing.clone(), self.viewing.clone());

        let faces = Choice::new(
            "face",
            ViewerFace::LABEL,
            ViewerFace::NAMES,
            chosen,
            move |index, _, cx| {
                let camera = ViewerCamera::on(ViewerFace::ALL[index]);

                choosing.update(cx, |viewing, cx| {
                    viewing.change(|viewer| viewer.look_from(camera), cx);
                });
            },
        )
        .segmented();
        let whole = seen.is_moved.then(|| {
            Button::new("whole", ViewerCamera::WHOLE)
                .look(Look::Bare)
                .on_press(move |_, cx| {
                    turning.update(cx, |viewing, cx| {
                        viewing.change(|viewer| viewer.step(ViewerStep::Whole), cx);
                    });
                })
        });

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(faces)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .children(whole)
                    .child(self.step(
                        "farther",
                        ViewerCamera::FARTHER,
                        Icon::Minus,
                        ViewerStep::Farther,
                    ))
                    .child(self.step(
                        "closer",
                        ViewerCamera::CLOSER,
                        Icon::Plus,
                        ViewerStep::Closer,
                    )),
            )
            .into_any_element()
    }

    fn layers(&self, seen: &Seen, skin: Skin) -> AnyElement {
        let is_at_the_top = seen.layer + 1 >= seen.layers;
        let is_at_the_bottom = seen.layer == 0;
        let turning = self.viewing.clone();

        let down = self
            .step(
                "layer-down",
                Viewer::LAYER_DOWN,
                Icon::Minus,
                ViewerStep::LayerDown,
            )
            .refused(is_at_the_bottom.then_some(Viewer::AT_THE_BOTTOM));
        let up = self
            .step(
                "layer-up",
                Viewer::LAYER_UP,
                Icon::Plus,
                ViewerStep::LayerUp,
            )
            .refused(is_at_the_top.then_some(Viewer::AT_THE_TOP));
        let follow = seen.shown.can_follow.then(|| {
            Toggle::new(
                "follow",
                Viewer::FOLLOW,
                seen.shown.follows,
                move |follows, _, cx| {
                    turning.update(cx, |viewing, cx| {
                        viewing.change(|viewer| viewer.follow(follows), cx);
                    });
                },
            )
        });

        let line = (seen.layers > 1).then(|| {
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(down)
                .child(div().flex_1().min_w_0().child(self.slider.clone()))
                .child(up)
        });
        let words = seen.shown.layer.clone();
        let words = div()
            .debug_selector(|| words)
            .even_figures()
            .child(seen.shown.layer.clone());
        let printed = seen.shown.printed.clone().map(|printed| {
            let selector = printed.clone();

            div()
                .debug_selector(|| selector)
                .even_figures()
                .text_color(skin.muted)
                .child(printed)
        });

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .children(line)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(16.0))
                    .min_h(px(32.0))
                    .child(words)
                    .children(printed)
                    .children(follow.map(|follow| div().flex().ml_auto().child(follow))),
            )
            .into_any_element()
    }

    fn toolpaths(&self, seen: &Seen, skin: Skin) -> Card {
        let folder = Some(&seen.shown.folder)
            .filter(|folder| !folder.is_empty())
            .map(|folder| div().text_color(skin.muted).child(folder.clone()));
        let notes = seen.shown.notes.iter().map(|note| {
            let selector = note.clone();

            div()
                .debug_selector(|| selector)
                .text_color(skin.warning)
                .child(note.clone())
        });
        let offers = (!seen.shown.offers.is_empty()).then(|| {
            let offers = seen.shown.offers.iter();

            div()
                .flex()
                .flex_wrap()
                .gap(px(8.0))
                .children(offers.map(|offer| offered(offer, &self.on_load, Look::Plain)))
        });

        Card::new(seen.shown.name.clone())
            .children(folder)
            .child(self.faces(seen))
            .child(self.picture.clone())
            .child(self.layers(seen, skin))
            .children(notes)
            .children(offers)
    }
}

impl Render for OpenFile {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let is_wide = window.viewport_size().width >= px(TWO_COLUMNS_FROM);
        let Some(seen) = &self.seen else {
            return div();
        };

        let colours = Card::new(Viewer::COLOURS).child(legend(
            &self.viewing,
            &seen.shown.legend,
            seen.shown.shows_all,
            seen.colouring,
            seen.shows_moves,
            skin,
        ));
        let toolpaths = self.toolpaths(seen, skin);

        div().flex().gap(px(GAP)).map(|page| {
            if is_wide {
                page.items_start()
                    .child(div().flex_1().min_w_0().child(toolpaths))
                    .child(div().flex_none().w(relative(0.3)).child(colours))
            } else {
                page.flex_col()
                    .child(div().w_full().child(toolpaths))
                    .child(div().w_full().child(colours))
            }
        })
    }
}
