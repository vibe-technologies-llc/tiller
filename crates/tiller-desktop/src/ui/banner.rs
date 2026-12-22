use std::time::Duration;

use gpui::{
    AnyElement, Context, Entity, FontWeight, IntoElement, Render, Role, SharedString, Task, Window,
    div, prelude::*, px,
};
use tiller_client::{Phase, Summary, Tone, format};
use tiller_link::Standing;

use crate::{
    clock::since_the_epoch,
    connection::{Feed, Watch},
    desk::Desk,
    ui::{
        controls::{ActionButton, Controls},
        fonts::MONO,
        parts::{
            button::{Button, Look},
            icon::{Glyph, Icon},
        },
        skin::Skin,
    },
};

const SECOND: Duration = Duration::from_secs(1);

pub struct Banner {
    desk: Entity<Desk>,
    controls: Controls,
    trouble: Watch<Option<Summary>>,
    old_since: Watch<Option<Duration>>,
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
            trouble: Watch::new(connection, Feed::Printer, cx, |session| {
                let summary = session.summary();

                (summary.is_trouble && session.phase() != Phase::Opening).then_some(summary)
            }),
            old_since: Watch::new(connection, Feed::Printer, cx, |session| {
                session.known().old_since
            }),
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
            .trouble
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
            let age = format::relative(since, since_the_epoch());

            div()
                .text_color(skin.muted)
                .child(format!("Temperatures and job are as they were {age}."))
                .into_any_element()
        })
    }

    fn away(&self, standing: &Standing, skin: Skin, cx: &mut Context<Self>) -> AnyElement {
        let problem = standing
            .problem()
            .map_or_default(|problem| format::sentence(&problem.to_string()));
        let next_attempt = match standing {
            Standing::Waiting { until, .. } => {
                let wait = until.saturating_sub(since_the_epoch()).as_secs_f64().ceil();
                let wait = Duration::try_from_secs_f64(wait).unwrap_or_default();

                format!("Trying again in {}.", format::duration(wait))
            }

            _ => "Trying again now.".to_owned(),
        };
        let already_trying =
            matches!(standing, Standing::Connecting { .. }).then_some("Already trying");
        let connection = self.controls.connection.clone();

        frame(
            Tone::Warning,
            Icon::Unplugged,
            format!("No connection to {}", self.printer_name(cx)),
            skin,
        )
        .child(format!("{problem} {next_attempt}"))
        .children(self.age(skin))
        .child(
            buttons().child(
                Button::new("try-now", "Try now")
                    .icon(Icon::Restart)
                    .refused(already_trying)
                    .on_press(move |_, cx| connection.read(cx).check_now()),
            ),
        )
        .into_any_element()
    }

    fn klipper_trouble(&self, trouble: &Summary, skin: Skin) -> AnyElement {
        let icon = if trouble.tone == Tone::Danger {
            Icon::Warning
        } else {
            Icon::Waiting
        };
        let has_remedies = !self.remedies.is_empty();

        frame(trouble.tone, icon, trouble.headline, skin)
            .when(!trouble.words.is_empty(), |banner| {
                banner.child(
                    div()
                        .id("words")
                        .max_h(px(280.0))
                        .overflow_y_scroll()
                        .font_family(MONO)
                        .text_size(px(13.0))
                        .child(trouble.words.clone()),
                )
            })
            .when(!trouble.advice.is_empty(), |banner| {
                banner.child(trouble.advice)
            })
            .children(self.age(skin))
            .when(has_remedies, |banner| {
                banner.child(buttons().children(self.remedies.iter().cloned()))
            })
            .into_any_element()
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

        let shown = match &standing {
            Standing::Connecting { after: None } => Some(
                frame(
                    Tone::Quiet,
                    Icon::Waiting,
                    format!("Connecting to {}", self.printer_name(cx)),
                    skin,
                )
                .into_any_element(),
            ),

            Standing::Connecting { .. } | Standing::Waiting { .. } => {
                Some(self.away(&standing, skin, cx))
            }

            Standing::Connected => self
                .trouble
                .get()
                .as_ref()
                .map(|trouble| self.klipper_trouble(trouble, skin)),

            Standing::Closed => None,
        };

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
