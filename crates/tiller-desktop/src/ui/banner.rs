use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, Render, Role, SharedString, Task,
    Window, div, prelude::*, px,
};
use tiller_client::{
    CloudflareSignIn, Parting, Place, Relocation, Session, SigningIn, Stranger, Summary, Tone,
    Trouble, format,
};
use tiller_link::{Address, LinkError, Standing};

use crate::{
    clock::since_the_epoch,
    connection::{Feed, Watch},
    desk::{Desk, MovedPrinter, OtherWay, Search},
    ui::{
        cloudflare::sign_in_at_cloudflare,
        controls::{ActionButton, Controls},
        dialogs::ask_for_a_printer,
        fonts::{EvenFigures as _, MONO},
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
const SEARCHING_FOR_A_PASS: &str = "tiller is asking the system's secret store for your sign-in at \
                                    Cloudflare, which may want to be unlocked first.";
const NOT_FOUND: &str = "The system's secret store has no key for it any more.";
const SEARCH_AGAIN: &str = "Look again";

const SECOND: Duration = Duration::from_secs(1);
const A_WHILE: Duration = Duration::from_secs(30);

pub struct Banner {
    desk: Entity<Desk>,
    controls: Controls,
    with_klipper: Watch<Option<Summary>>,
    _parting: Watch<Option<Parting>>,
    old_since: Watch<Option<Duration>>,
    wants_a_key: Watch<bool>,
    remedies: Vec<Entity<ActionButton>>,
    offered: Vec<tiller_client::Action>,
    counting: Option<Counting>,
}

struct Counting {
    every: Duration,
    _task: Task<()>,
}

impl Banner {
    pub fn new(desk: Entity<Desk>, controls: Controls, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;

        cx.observe(connection, |_, _, cx| cx.notify()).detach();
        cx.observe(&desk, |_, _, cx| cx.notify()).detach();

        Self {
            with_klipper: Watch::new(connection, Feed::Printer, cx, Session::trouble_with_klipper),
            _parting: Watch::new(connection, Feed::Printer, cx, |session| {
                session.computer().parting()
            }),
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

    fn count(&mut self, every: Option<Duration>, cx: &mut Context<Self>) {
        if self.counting.as_ref().map(|counting| counting.every) == every {
            return;
        }

        self.counting = every.map(|every| Counting {
            every,
            _task: cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(every).await;

                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        return;
                    }
                }
            }),
        });
    }

    fn sign_in_at_cloudflare(&self, label: &'static str) -> Button {
        let (desk, overlays) = (self.desk.clone(), self.controls.overlays.clone());

        Button::new("sign-in-at-cloudflare", label)
            .icon(Icon::Key)
            .on_press(move |window, cx| {
                if let Some(printer) = desk.read(cx).shown().cloned() {
                    sign_in_at_cloudflare(&desk, &overlays, &printer, window, cx);
                }
            })
    }

    fn offer(&self, OtherWay { address, place }: OtherWay, skin: Skin) -> Frame {
        let named = match place {
            Place::Home => address.to_string(),
            Place::Away => address.host().to_owned(),
        };
        let answer = |take: bool| {
            let (desk, address) = (self.desk.clone(), address.clone());

            move |_: &mut Window, cx: &mut App| {
                desk.update(cx, |desk, cx| {
                    let Some(shown) = desk.shown().map(|printer| printer.address.0.clone()) else {
                        return;
                    };

                    if take {
                        desk.take_the_other_way(&shown, Some(address.clone()), cx);
                    } else {
                        desk.decline_the_other_way(&shown, address.clone(), cx);
                    }
                });
            }
        };

        frame(Tone::Quiet, Icon::Plus, place.offer(&named), skin)
            .called("offer")
            .child(
                buttons()
                    .child(Button::new("take-it", Place::TAKE_IT).on_press(answer(true)))
                    .child(Button::new("decline-it", Place::DECLINE_IT).on_press(answer(false))),
            )
    }

    fn moved(&self, moved: MovedPrinter, is_moving: bool, skin: Skin) -> Frame {
        let words = Relocation::offer(&moved.name, &moved.to.to_string());
        let (taking, keeping) = (self.desk.clone(), self.desk.clone());
        let (taken, kept) = (moved.clone(), moved);

        frame(Tone::Quiet, Icon::Plus, words, skin)
            .called("moved")
            .child(
                buttons()
                    .child(
                        Button::new("use-new-address", Relocation::USE_IT)
                            .busy(is_moving)
                            .on_press(move |_, cx| {
                                taking.update(cx, |desk, cx| {
                                    desk.use_the_new_address(taken.clone(), cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("keep-old-address", Relocation::KEEP_THE_OLD).on_press(
                            move |_, cx| {
                                keeping.update(cx, |desk, cx| {
                                    desk.decline_the_new_address(kept.clone(), cx);
                                });
                            },
                        ),
                    ),
            )
    }

    fn aside(&self, skin: Skin, cx: &Context<Self>) -> Option<Frame> {
        let connection = self.controls.connection.read(cx);

        let warning = connection
            .pass()
            .filter(|_| connection.place() == Some(Place::Away))
            .and_then(|pass| pass.warning(since_the_epoch()));

        if let Some(warning) = warning {
            let again = self.sign_in_at_cloudflare(CloudflareSignIn::AGAIN);

            return Some(
                frame(Tone::Quiet, Icon::Key, warning, skin)
                    .called("ends-soon")
                    .child(buttons().child(again)),
            );
        }

        self.desk
            .read(cx)
            .offered_way(cx)
            .map(|offered| self.offer(offered, skin))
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

    fn away(&self, standing: &Standing, banner: Frame, skin: Skin, cx: &Context<Self>) -> Frame {
        let problem = standing.problem().map_or_default(|problem| {
            if problem.only_a_sign_in_is_missing() {
                CloudflareSignIn::WANTED.to_owned()
            } else {
                format::sentence(&problem.to_string())
            }
        });
        let next_attempt = next_attempt(standing);

        let asks_to_sign_in = standing
            .problem()
            .is_some_and(LinkError::is_answered_by_signing_in);
        let sign_in = asks_to_sign_in.then(|| {
            self.sign_in_at_cloudflare(CloudflareSignIn::SIGN_IN)
                .look(Look::Primary)
        });
        let about_the_pass = match self.desk.read(cx).pass_search() {
            Search::UnderWay if asks_to_sign_in => Some(SEARCHING_FOR_A_PASS.to_owned()),
            Search::Failed { words } if asks_to_sign_in => Some(words.clone()),
            _ => None,
        };

        banner
            .child(
                div()
                    .even_figures()
                    .child(format!("{problem} {next_attempt}")),
            )
            .children(about_the_pass)
            .children(self.age(skin))
            .child(buttons().children(sign_in).child(self.try_now(standing)))
    }

    fn a_stranger(
        &self,
        (address, stranger): (&Address, &Stranger),
        standing: &Standing,
        skin: Skin,
        cx: &Context<Self>,
    ) -> Frame {
        let name = self.printer_name(cx);
        let from_outside = standing
            .problem()
            .and_then(LinkError::from_outside)
            .map(|problem| format::sentence(&format!("From outside: {problem}")));
        let sign_in = standing
            .problem()
            .is_some_and(LinkError::is_answered_by_signing_in)
            .then(|| self.sign_in_at_cloudflare(CloudflareSignIn::SIGN_IN));
        let is_found_already = self.desk.read(cx).moved_printer().is_some();

        let (taking, seen) = (self.desk.clone(), stranger.seen.clone());
        let (desk, overlays) = (self.desk.clone(), self.controls.overlays.clone());

        let look_for_it = (!is_found_already).then(|| {
            Button::new("look-for-it", Stranger::LOOK_FOR_IT)
                .on_press(move |window, cx| ask_for_a_printer(&desk, &overlays, window, cx))
        });

        a_stranger(&name, &address.to_string(), stranger, skin)
            .children(from_outside)
            .child(div().even_figures().child(next_attempt(standing)))
            .children(self.age(skin))
            .child(
                buttons()
                    .children(look_for_it)
                    .child(it_is_the_same(move |_, cx| {
                        taking.update(cx, |desk, cx| {
                            desk.it_is_the_same_printer(seen.clone(), cx);
                        });
                    }))
                    .children(sign_in)
                    .child(self.try_now(standing)),
            )
    }

    fn try_now(&self, standing: &Standing) -> Button {
        let already_trying =
            matches!(standing, Standing::Connecting { .. }).then_some(Trouble::ALREADY_TRYING);
        let connection = self.controls.connection.clone();

        Button::new("try-now", Trouble::TRY_NOW)
            .icon(Icon::Restart)
            .refused(already_trying)
            .on_press(move |_, cx| connection.read(cx).check_now())
    }

    fn parted(&self, parting: Parting, is_gone: bool, standing: &Standing, banner: Frame) -> Frame {
        banner.child(parting.words()).when(is_gone, |banner| {
            banner
                .child(div().even_figures().child(next_attempt(standing)))
                .child(buttons().child(self.try_now(standing)))
        })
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

impl Render for Banner {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_the_remedies(cx);

        let skin = Skin::of(cx);
        let standing = self.controls.connection.read(cx).standing().clone();
        let is_counting =
            matches!(standing, Standing::Waiting { .. }) || self.old_since.get().is_some();
        let is_away = standing.place() == Some(Place::Away);

        self.count(
            is_counting.then_some(SECOND).or(is_away.then_some(A_WHILE)),
            cx,
        );

        let trouble = self
            .controls
            .connection
            .read(cx)
            .read(|session| Trouble::over(standing.line(), session));
        let stranger = standing
            .problem()
            .and_then(LinkError::stranger)
            .map(|met| self.a_stranger(met, &standing, skin, cx));
        let shown = stranger.or_else(|| {
            let trouble = trouble?;
            let banner = frame(
                trouble.tone(),
                trouble.icon(),
                trouble.headline(&self.printer_name(cx)),
                skin,
            );

            Some(match &trouble {
                Trouble::Reaching => banner,
                Trouble::Away => self.away(&standing, banner, skin, cx),

                Trouble::Parted { parting, is_gone } => {
                    self.parted(*parting, *is_gone, &standing, banner)
                }

                Trouble::Klipper(summary) if *self.wants_a_key.get() => {
                    self.without_a_key(summary, banner, cx)
                }

                Trouble::Klipper(summary) => self.with_klipper(summary, banner, skin),
            })
        });

        let desk = self.desk.read(cx);
        let moved = desk
            .moved_printer()
            .map(|moved| self.moved(moved, desk.is_moving(), skin));
        let aside = self.aside(skin, cx);

        div().children(
            shown
                .into_iter()
                .chain(moved)
                .chain(aside)
                .map(|banner| div().pb(px(20.0)).child(banner)),
        )
    }
}

pub fn a_stranger(name: &str, address: &str, stranger: &Stranger, skin: Skin) -> Frame {
    frame(Tone::Warning, Icon::Warning, Stranger::headline(name), skin)
        .called("stranger")
        .child(stranger.words(name, address))
}

pub fn it_is_the_same(on_press: impl Fn(&mut Window, &mut App) + 'static) -> Button {
    Button::new("it-is-the-same", Stranger::IT_IS_THE_SAME).on_press(on_press)
}

pub struct Frame {
    name: &'static str,
    tone: Tone,
    icon: Icon,
    headline: SharedString,
    skin: Skin,
    body: Vec<AnyElement>,
}

fn frame(tone: Tone, icon: Icon, headline: impl Into<SharedString>, skin: Skin) -> Frame {
    Frame {
        name: "banner",
        tone,
        icon,
        headline: headline.into(),
        skin,
        body: Vec::new(),
    }
}

impl Frame {
    fn called(self, name: &'static str) -> Self {
        Self { name, ..self }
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
            .id(self.name)
            .debug_selector(|| self.name.to_owned())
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

fn next_attempt(standing: &Standing) -> String {
    let until = match standing {
        Standing::Waiting { until, .. } => Some(*until),
        Standing::Connecting { .. } | Standing::Connected(_) | Standing::Closed => None,
    };

    Trouble::next_attempt(until, since_the_epoch())
}

pub fn buttons() -> gpui::Div {
    div().flex().flex_wrap().gap(px(8.0)).pt(px(4.0))
}
