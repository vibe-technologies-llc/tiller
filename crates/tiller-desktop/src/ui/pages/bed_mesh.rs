mod by_hand;
mod legend;
mod map;
mod measure;
mod numbers;
mod profiles;
mod shape;
mod surface;

use gpui::{
    Context, Div, Entity, FontWeight, IntoElement, Render, Subscription, Window, div, prelude::*,
    px,
};
use tiller_client::{BedShape, Flatness, Grade, MeshBlank, Topic};
use tiller_protocol::objects::BED_MESH;

use self::{by_hand::ByHandCard, measure::MeasureCard, profiles::ProfilesCard, shape::ShapeCard};
pub use self::{
    by_hand::{ByHandBar, by_hand_sample},
    map::BedMap,
    surface::BedSurface,
};
use crate::{
    connection::{Connection, Feed, Heard, Watch},
    ui::{
        controls::Controls,
        parts::{
            card::Card,
            empty::Empty,
            figures::Figures,
            icon::{Glyph, Icon},
        },
        skin::Skin,
    },
};

const TWO_COLUMNS_FROM: f32 = 1200.0;
const GAP: f32 = 20.0;
const COLUMNS: u16 = 2;
const NARROW_COLUMNS: u16 = 3;

pub struct BedMesh {
    by_hand: Entity<ByHandCard>,
    shape: Entity<ShapeCard>,
    measure: Entity<MeasureCard>,
    profiles: Entity<ProfilesCard>,
    flatness: Watch<Option<Flatness>>,
    blank: Option<MeshBlank>,
    _following: Subscription,
}

fn the_bed() -> Feed {
    Feed::Object(BED_MESH.to_owned())
}

impl BedMesh {
    pub fn new(controls: &Controls, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;
        let by_hand = cx.new(|cx| ByHandCard::new(controls, cx));

        cx.observe(&by_hand, |_, _, cx| cx.notify()).detach();

        Self {
            by_hand,
            shape: cx.new(|cx| ShapeCard::new(connection, cx)),
            measure: cx.new(|cx| MeasureCard::new(controls, window, cx)),
            profiles: cx.new(|cx| ProfilesCard::new(controls, window, cx)),
            flatness: Watch::new(connection, the_bed(), cx, |session| {
                Flatness::of(&BedShape::of(session)?)
            }),
            blank: connection.read(cx).read(MeshBlank::of),
            _following: cx.subscribe(connection, |page, connection, Heard(changes), cx| {
                if Feed::Printer.is_touched_by(changes) || changes.is_about(Topic::Mesh) {
                    page.look_again(&connection, cx);
                }
            }),
        }
    }

    fn look_again(&mut self, connection: &Entity<Connection>, cx: &mut Context<Self>) {
        let blank = connection.read(cx).read(MeshBlank::of);

        if self.blank != blank {
            self.blank = blank;
            cx.notify();
        }
    }

    #[cfg(test)]
    pub fn looked_at(&self, cx: &gpui::App) -> tiller_client::SurfaceView {
        self.shape.read(cx).surface().read(cx).looked_at()
    }

    #[cfg(test)]
    pub fn times_drawn(&self, cx: &gpui::App) -> usize {
        self.shape.read(cx).times_drawn
    }
}

impl Render for BedMesh {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_wide = window.viewport_size().width >= px(TWO_COLUMNS_FROM);
        let can_have_a_mesh = self
            .blank
            .as_ref()
            .is_none_or(|blank| blank.can_have_a_mesh);

        let picture = match &self.blank {
            Some(blank) => {
                Empty::new(Icon::BedMesh, blank.title, blank.words.clone()).into_any_element()
            }

            None => self.shape.clone().into_any_element(),
        };
        let flatness = self
            .flatness
            .get()
            .as_ref()
            .map(|flatness| flat_card(flatness, is_wide, skin));

        let side = column().children(flatness).when(can_have_a_mesh, |side| {
            side.child(self.measure.clone())
                .child(self.profiles.clone())
        });

        let mesh = div().flex().gap(px(GAP)).map(|page| {
            if is_wide {
                page.items_start()
                    .child(column().flex_1().child(picture))
                    .child(side.flex_none().w(gpui::relative(0.41)))
            } else {
                page.flex_col()
                    .child(column().w_full().child(picture))
                    .child(side.w_full())
            }
        });

        let has_by_hand = self.by_hand.read(cx).is_active();

        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .when(has_by_hand, |page| page.child(self.by_hand.clone()))
            .child(mesh)
    }
}

fn column() -> Div {
    div().flex().flex_col().min_w_0().gap(px(GAP))
}

fn sign_of(grade: Grade) -> Icon {
    if grade == Grade::Good {
        Icon::Check
    } else {
        Icon::Warning
    }
}

fn flat_card(flatness: &Flatness, is_wide: bool, skin: Skin) -> Card {
    let selector = flatness.headline.clone();
    let words = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(px(4.0))
        .child(
            div()
                .debug_selector(|| selector)
                .font_weight(FontWeight::SEMIBOLD)
                .child(flatness.headline.clone()),
        )
        .children(flatness.findings.iter().map(|finding| {
            let selector = finding.clone();

            div().debug_selector(|| selector).child(finding.clone())
        }))
        .child(div().text_color(skin.muted).child(flatness.advice.clone()));

    Card::new(Flatness::TITLE)
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(10.0))
                .child(Glyph::new(sign_of(flatness.grade)).colour(skin.tone(flatness.grade.tone())))
                .child(words),
        )
        .child(Figures::new(
            flatness.figures.clone(),
            if is_wide { COLUMNS } else { NARROW_COLUMNS },
        ))
        .child(div().text_color(skin.muted).child(Flatness::RULE))
}
