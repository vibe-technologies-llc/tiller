use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, Entity, FocusHandle, FontWeight, IntoElement, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use tiller_client::{AboutPrint, Action, HistoryBlank, LookedUp, Section, Session};

use super::{nothing_to_show, on_news};
use crate::{
    clock::{seconds_east, since_the_epoch},
    ui::{
        controls::{ActionButton, Controls},
        parts::{
            button::{Button, Look},
            card::Card,
            picture::Picture,
        },
        skin::Skin,
    },
};

const PICTURE_SIDE: f32 = 240.0;
const PICTURE_PIXELS: u32 = 480;
const TWO_COLUMNS_FROM: f32 = 1000.0;
const PRINT_AGAIN: &str = "Print again";
const GAP: f32 = 20.0;
const BARE_PADDING: f32 = 15.0;

type GoBack = Rc<dyn Fn(&mut Window, &mut App)>;
type Told = Result<AboutPrint, Option<HistoryBlank>>;

pub struct About {
    controls: Controls,
    id: String,
    told: Told,
    picture: Entity<Picture>,
    again: Option<Entity<ActionButton>>,
    deletion: Option<Entity<ActionButton>>,
    go_back: GoBack,
    back: FocusHandle,
    _following: Subscription,
}

impl About {
    pub fn new(
        controls: Controls,
        id: String,
        go_back: impl Fn(&mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let connection = controls.connection.clone();
        let back = cx.focus_handle().tab_stop(true);
        let shown = id.clone();

        let picture = cx.new(|cx| {
            Picture::new(
                connection.clone(),
                move |session| tell(session, &shown).ok()?.picture,
                cx,
            )
        });

        connection.read(cx).look_up_print(&id);
        connection.read(cx).read_prices();
        window.focus(&back, cx);

        let mut about = Self {
            _following: on_news(&connection, cx, Self::look_again),
            told: Err(None),
            controls,
            id,
            picture,
            again: None,
            deletion: None,
            go_back: Rc::new(go_back),
            back,
        };

        about.look_again(cx);
        about
    }

    pub fn look_again(&mut self, cx: &mut Context<Self>) {
        let told = self
            .controls
            .connection
            .read(cx)
            .read(|session| tell(session, &self.id));

        if told == self.told {
            return;
        }

        let known = self.told.as_ref().ok();
        let now = told.as_ref().ok();
        let again = now.and_then(|about| about.again.clone());
        let deletion = now.and_then(|about| about.deletion.clone());

        let had_the_same = known.map(|about| (&about.again, &about.deletion))
            == now.map(|about| (&about.again, &about.deletion));

        if !had_the_same {
            let button = |action: Action, look, cx: &mut Context<Self>| {
                cx.new(|cx| ActionButton::new(self.controls.clone(), action, look, cx))
            };

            self.again = again.map(|action| {
                let button = button(action.clone(), Look::Primary, cx);

                button.update(cx, |button, cx| button.turn_into(action, PRINT_AGAIN, cx));
                button
            });
            self.deletion = deletion.map(|action| button(action, Look::Danger, cx));
        }

        self.told = told;
        cx.notify();
    }

    fn head(&self, about: &AboutPrint, skin: Skin) -> Div {
        let state = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .text_size(px(13.0))
            .text_color(skin.muted)
            .child(div().size(px(8.0)).rounded_full().bg(skin.tone(about.tone)))
            .child(about.headline);
        let not_again = about
            .not_again
            .map(|reason| Button::new("not-again", PRINT_AGAIN).refused(Some(reason)));
        let buttons = div()
            .flex()
            .gap(px(8.0))
            .pt(px(10.0))
            .children(self.again.clone())
            .children(not_again)
            .children(self.deletion.clone());

        div()
            .flex()
            .items_center()
            .gap(px(24.0))
            .child(
                div()
                    .flex_none()
                    .size(px(PICTURE_SIDE))
                    .child(self.picture.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(6.0))
                    .when(!about.folder.is_empty(), |words| {
                        words.child(div().text_color(skin.muted).child(about.folder.clone()))
                    })
                    .child(
                        div()
                            .id("past-print-name")
                            .debug_selector(|| "past-print-name".to_owned())
                            .text_size(px(20.0))
                            .line_height(px(27.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(about.name.clone()),
                    )
                    .child(state)
                    .child(about.why)
                    .child(buttons),
            )
    }
}

fn tell(session: &Session, id: &str) -> Told {
    match session.prints().print(id) {
        LookedUp::Found(print) => Ok(AboutPrint::of(
            session,
            &print,
            PICTURE_PIXELS,
            since_the_epoch(),
            seconds_east,
        )),
        LookedUp::Reading | LookedUp::Missing => Err(HistoryBlank::of_one(session, id)),
    }
}

fn facts(section: &Section, skin: Skin) -> Card {
    let facts = section.facts.iter().map(|(label, value)| {
        let spoken = format!("{label}: {value}");
        let selector = spoken.clone();

        div()
            .id(SharedString::from(label.clone()))
            .role(gpui::Role::ListItem)
            .debug_selector(|| selector)
            .aria_label(spoken)
            .flex()
            .gap(px(12.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(skin.muted)
                    .child(label.clone()),
            )
            .child(div().flex_1().min_w_0().child(value.clone()))
    });

    Card::new(section.title).child(
        div()
            .id("facts")
            .role(gpui::Role::List)
            .flex()
            .flex_col()
            .gap(px(8.0))
            .children(facts),
    )
}

fn sections(about: &AboutPrint, is_wide: bool, skin: Skin) -> Div {
    let half = about.sections.len().div_ceil(2);
    let columns = if is_wide {
        about.sections.chunks(half.max(1)).collect()
    } else {
        vec![about.sections.as_slice()]
    };

    div()
        .flex()
        .items_start()
        .gap(px(GAP))
        .children(columns.into_iter().map(|column| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(GAP))
                .children(column.iter().map(|section| facts(section, skin)))
        }))
}

impl Render for About {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_wide = window.viewport_size().width >= px(TWO_COLUMNS_FROM);
        let go_back = self.go_back.clone();
        let back = div().flex().ml(px(-BARE_PADDING)).child(
            Button::new("back", "← All prints")
                .look(Look::Bare)
                .focus(&self.back)
                .on_press(move |window, cx| go_back(window, cx)),
        );

        let below: Vec<AnyElement> = match &self.told {
            Ok(about) => vec![
                self.head(about, skin).into_any_element(),
                sections(about, is_wide, skin).into_any_element(),
            ],

            Err(blank) => blank
                .iter()
                .map(|blank| nothing_to_show(blank, &self.controls.connection).into_any_element())
                .collect(),
        };

        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(back)
            .children(below)
    }
}
