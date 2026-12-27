use gpui::{
    Context, Div, Entity, FontWeight, IntoElement, Render, Role, Window, div, prelude::*, px,
};
use tiller_client::{Action, JobCard, Page};

use crate::{
    clock::seconds_east,
    connection::{Feed, Watch},
    desk::Desk,
    ui::{
        controls::{ActionButton, Controls},
        fonts::EvenFigures as _,
        frame::corners,
        navigation::Navigation,
        parts::{
            button::Look,
            icon::Icon,
            picture::Picture,
            sight::{KeepsInSight as _, a_stop},
        },
        skin::Skin,
    },
};

const PICTURE: f32 = 48.0;
const DEED: f32 = 40.0;

pub struct NowPrinting {
    desk: Entity<Desk>,
    card: Watch<Option<JobCard>>,
    picture: Entity<Picture>,
    next: Entity<ActionButton>,
    cancel: Entity<ActionButton>,
}

impl NowPrinting {
    pub const HEIGHT: f32 = 76.0;

    pub fn new(
        controls: &Controls,
        desk: &Entity<Desk>,
        picture: Entity<Picture>,
        cx: &mut Context<Self>,
    ) -> Self {
        let button = |action, look, cx: &mut Context<Self>| {
            cx.new(|cx| ActionButton::new(controls.clone(), action, look, cx).filling())
        };
        let next = button(Action::Pause, Look::Primary, cx);
        let cancel = button(Action::Cancel, Look::Plain, cx);

        cancel.update(cx, |cancel, cx| cancel.draw_as(Icon::Close, cx));
        cx.observe_self(Self::offer_what_comes_next).detach();

        let mut bar = Self {
            desk: desk.clone(),
            card: Watch::new(&controls.connection, Feed::Printer, cx, |session| {
                JobCard::of(session, seconds_east).filter(|card| card.can_end)
            }),
            picture,
            next,
            cancel,
        };

        bar.offer_what_comes_next(cx);
        bar
    }

    pub fn has_a_print(&self) -> bool {
        self.card.get().is_some()
    }

    fn offer_what_comes_next(&mut self, cx: &mut Context<Self>) {
        let Some(deed) = self.card.get().as_ref().map(|card| card.deed.clone()) else {
            return;
        };
        let icon = match deed.action {
            Action::Pause => Icon::Pause,
            _ => Icon::Play,
        };

        self.next.update(cx, |next, cx| {
            next.turn_into(deed.action, &deed.label, cx);
            next.draw_as(icon, cx);
        });
    }

    fn about(
        &self,
        card: &JobCard,
        skin: Skin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let desk = self.desk.clone();
        let stop = a_stop("now-printing-stop", window, cx);
        let state = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .text_size(px(12.0))
            .line_height(px(17.0))
            .text_color(skin.muted)
            .child(
                div()
                    .flex_none()
                    .size(px(7.0))
                    .rounded_full()
                    .bg(skin.tone(card.tone)),
            )
            .child(card.headline);

        div()
            .id("now-printing")
            .debug_selector(|| "now-printing".to_owned())
            .keeps_in_sight(&stop)
            .role(Role::Link)
            .aria_label(format!(
                "{}, {}, {}. Open the dashboard",
                card.name, card.headline, card.share
            ))
            .relative()
            .flex()
            .items_center()
            .gap(px(12.0))
            .min_w_0()
            .p(px(6.0))
            .rounded(px(12.0))
            .cursor_pointer()
            .hover(|about| about.bg(Skin::tinted(skin.text, 0.06)))
            .focus_visible(|about| skin.ring(about))
            .on_click(move |_, _, cx| {
                desk.update(cx, |desk, cx| desk.open_page(Page::Dashboard, cx));
            })
            .child(
                div()
                    .flex_none()
                    .size(px(PICTURE))
                    .child(self.picture.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(card.name.clone()),
                    )
                    .child(state),
            )
    }

    fn deeds(&self) -> Div {
        let round =
            |button: &Entity<ActionButton>| div().flex_none().size(px(DEED)).child(button.clone());

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.0))
            .child(round(&self.next))
            .child(round(&self.cancel))
    }
}

fn how_far(card: &JobCard, skin: Skin) -> Div {
    let left = card.left.clone().map(|left| {
        div()
            .flex()
            .gap(px(5.0))
            .text_size(px(13.0))
            .text_color(skin.muted)
            .child(div().even_figures().child(left))
            .child("left")
    });

    div()
        .flex()
        .items_baseline()
        .justify_end()
        .gap(px(12.0))
        .whitespace_nowrap()
        .when(card.is_old, |far| far.text_color(skin.muted))
        .children(left)
        .child(
            div()
                .even_figures()
                .text_size(px(22.0))
                .line_height(px(28.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(card.share.clone()),
        )
}

impl Render for NowPrinting {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let corners = corners(window);
        let is_narrow = Navigation::is_narrow(window);
        let card = self.card.get().clone();

        let Some(card) = card else {
            return div();
        };

        let tint = self.picture.read(cx).tint();
        let ground = tint.map_or(skin.panel, |tint| skin.wash(tint));

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(16.0))
            .h(px(Self::HEIGHT))
            .pl(px(10.0))
            .pr(px(24.0))
            .bg(gpui::linear_gradient(
                90.0,
                gpui::linear_color_stop(ground, 0.0),
                gpui::linear_color_stop(skin.panel, 1.0),
            ))
            .border_t_1()
            .border_color(skin.border)
            .rounded_bl(corners.bottom_left)
            .rounded_br(corners.bottom_right)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .child(self.about(&card, skin, window, cx)),
            )
            .child(self.deeds())
            .child(how_far(&card, skin).map(|far| {
                if is_narrow {
                    far.flex_none()
                } else {
                    far.flex_1().min_w_0()
                }
            }))
    }
}
