use std::time::Duration;

use gpui::{
    AnyElement, Context, Entity, FontWeight, IntoElement, Render, Role, SharedString, Task, Window,
    div, prelude::*, px,
};
use tiller_client::{Line, Session, SigningIn, Summary, Tone, Trouble, format};
use tiller_link::Standing;

use crate::{
    clock::since_the_epoch,
    connection::{Feed, Watch},
    desk::{Desk, Search},
    ui::{
        controls::{ActionButton, Controls},
        fonts::MONO,
        parts::{
            button::{Button, Look},
            icon::{Glyph, Icon},
        },
        signing::ask_for_a_key,
        skin::Skin,
    },
};

const SEARCHING: &str = "tiller is asking the system's secret store for the key, which may want \
                         to be unlocked first.";
const NOT_FOUND: &str = "The system's secret store has no key for it any more.";
const SEARCH_AGAIN: &str = "Look again";

const SECOND: Duration = Duration::from_secs(1);

pub struct Banner {
    desk: Entity<Desk>,
    controls: Controls,
    with_klipper: Watch<Option<Summary>>,
    old_since: Watch<Option<Duration>>,
    wants_a_key: Watch<bool>,
    remedies: Vec<Entity<ActionButton>>,
    offered: Vec<tiller_client::Action>,
    counting: Option<Task<()>>,
}

impl Banner {
    pub fn new(desk: Entity<Desk>, controls: Controls, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;

        cx.observe(connection, |_, _, cx| cx.notify()).detach();
        cx.observe(&desk, |_, _, cx| cx.notify()).detach();

        Self {
            with_klipper: Watch::new(connection, Feed::Printer, cx, Session::trouble_with_klipper),
            old_since: Watch::new(connection, Feed::Printer, cx, |session| {
                session.known().old_since
            }),
            wants_a_key: Watch::new(connection, Feed::Printer, cx, Session::wants_a_key),
            desk,
            controls,
            remedies: Vec::new(),
            offered: Vec::new(),
            counting: None,
        }
    }

    fn count(&mut self, is_needed: bool, cx: &mut Context<Self>) {
        if !is_needed {
            self.counting = None;
        } else if self.counting.is_none() {
            self.counting = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(SECOND).await;

                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        return;
                    }
                }
            }));
        }
    }

    fn follow_the_remedies(&mut self, cx: &mut Context<Self>) {
        let offered = self
            .with_klipper
            .get()
            .as_ref()
            .map_or(&[][..], |trouble| trouble.remedies);

        if self.offered == offered {
            return;
        }

        self.remedies = offered
            .iter()
            .enumerate()
            .map(|(index, action)| {
                let look = if index == 0 {
                    Look::Primary
                } else {
                    Look::Plain
                };
                let controls = self.controls.clone();

                cx.new(|cx| ActionButton::new(controls, action.clone(), look, cx))
            })
            .collect();
        self.offered = offered.to_vec();
    }

    fn printer_name(&self, cx: &Context<Self>) -> String {
        self.desk
            .read(cx)
            .shown()
            .map_or_default(|printer| printer.name.clone())
    }

    fn age(&self, skin: Skin) -> Option<AnyElement> {
        self.old_since.get().map(|since| {
            div()
                .text_color(skin.muted)
                .child(Trouble::age_of_what_is_shown(since, since_the_epoch()))
                .into_any_element()
        })
    }

    fn away(&self, standing: &Standing, banner: Frame, skin: Skin) -> Frame {
        let problem = standing
            .problem()
            .map_or_default(|problem| format::sentence(&problem.to_string()));
        let until = match standing {
            Standing::Waiting { until, .. } => Some(*until),
            Standing::Connecting { .. } | Standing::Connected | Standing::Closed => None,
        };
        let next_attempt = Trouble::next_attempt(until, since_the_epoch());
        let already_trying =
            matches!(standing, Standing::Connecting { .. }).then_some(Trouble::ALREADY_TRYING);
        let connection = self.controls.connection.clone();

        banner
            .child(format!("{problem} {next_attempt}"))
            .children(self.age(skin))
            .child(
                buttons().child(
                    Button::new("try-now", Trouble::TRY_NOW)
                        .icon(Icon::Restart)
                        .refused(already_trying)
                        .on_press(move |_, cx| connection.read(cx).check_now()),
                ),
            )
    }

    fn without_a_key(&self, summary: &Summary, banner: Frame, cx: &Context<Self>) -> Frame {
        let banner = Frame {
            icon: Icon::Key,
            ..banner
        };
        let search = self.desk.read(cx).search().clone();
        let (is_failed, words) = match search {
            Search::NotBegun => (false, summary.advice.to_owned()),
            Search::UnderWay => (false, SEARCHING.to_owned()),
            Search::Fruitless => (false, format!("{} {NOT_FOUND}", summary.advice)),
            Search::Failed { words } => (true, format!("{} {words}", summary.advice)),
        };

        let (desk, overlays) = (self.desk.clone(), self.controls.overlays.clone());

        let sign_in = Button::new("sign-in", SigningIn::SIGN_IN)
            .icon(Icon::Key)
            .look(Look::Primary)
            .on_press(move |window, cx| {
                if let Some(printer) = desk.read(cx).shown().cloned() {
                    ask_for_a_key(&desk, &overlays, &printer, window, cx);
                }
            });
        let searching = self.desk.clone();
        let search_again = is_failed.then(|| {
            Button::new("search-again", SEARCH_AGAIN)
                .on_press(move |_, cx| searching.update(cx, Desk::look_for_the_key))
        });

        banner
            .child(words)
            .children(self.age(Skin::of(cx)))
            .child(buttons().child(sign_in).children(search_again))
    }

    fn with_klipper(&self, summary: &Summary, banner: Frame, skin: Skin) -> Frame {
        let has_remedies = !self.remedies.is_empty();

        banner
            .when(!summary.words.is_empty(), |banner| {
                banner.child(
                    div()
                        .id("words")
                        .max_h(px(280.0))
                        .overflow_y_scroll()
                        .font_family(MONO)
                        .text_size(px(13.0))
                        .child(summary.words.clone()),
                )
            })
            .when(!summary.advice.is_empty(), |banner| {
                banner.child(summary.advice)
            })
            .children(self.age(skin))
            .when(has_remedies, |banner| {
                banner.child(buttons().children(self.remedies.iter().cloned()))
            })
    }
}

fn line(standing: &Standing) -> Line {
    match standing {
        Standing::Connecting { after: None } => Line::Reaching,
        Standing::Connecting { .. } | Standing::Waiting { .. } => Line::Missed,
        Standing::Connected => Line::Up,
        Standing::Closed => Line::Closed,
    }
}

impl Render for Banner {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_the_remedies(cx);

        let skin = Skin::of(cx);
        let standing = self.controls.connection.read(cx).standing().clone();
        let is_counting =
            matches!(standing, Standing::Waiting { .. }) || self.old_since.get().is_some();

        self.count(is_counting, cx);

        let trouble = Trouble::over(line(&standing), self.with_klipper.get().clone());
        let shown = trouble.map(|trouble| {
            let banner = frame(
                trouble.tone(),
                trouble.icon(),
                trouble.headline(&self.printer_name(cx)),
                skin,
            );

            match &trouble {
                Trouble::Reaching => banner,
                Trouble::Away => self.away(&standing, banner, skin),

                Trouble::Klipper(summary) if *self.wants_a_key.get() => {
                    self.without_a_key(summary, banner, cx)
                }

                Trouble::Klipper(summary) => self.with_klipper(summary, banner, skin),
            }
        });

        div().children(shown.map(|banner| div().pb(px(20.0)).child(banner)))
    }
}

struct Frame {
    tone: Tone,
    icon: Icon,
    headline: SharedString,
    skin: Skin,
    body: Vec<AnyElement>,
}

fn frame(tone: Tone, icon: Icon, headline: impl Into<SharedString>, skin: Skin) -> Frame {
    Frame {
        tone,
        icon,
        headline: headline.into(),
        skin,
        body: Vec::new(),
    }
}

impl ParentElement for Frame {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.body.extend(elements);
    }
}

impl IntoElement for Frame {
    type Element = AnyElement;

    fn into_element(self) -> AnyElement {
        let ink = self.skin.tone(self.tone);

        div()
            .id("banner")
            .debug_selector(|| "banner".to_owned())
            .role(Role::Status)
            .aria_label(self.headline.clone())
            .flex()
            .gap(px(12.0))
            .p(px(16.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(ink)
            .bg(self.skin.panel)
            .child(Glyph::new(self.icon).colour(ink))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(15.0))
                            .line_height(px(21.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.headline),
                    )
                    .children(self.body),
            )
            .into_any_element()
    }
}

fn buttons() -> gpui::Div {
    div().flex().flex_wrap().gap(px(8.0)).pt(px(4.0))
}
