use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, Entity, ExternalPaths, FontWeight, IntoElement, Render, Role,
    ScrollHandle, Stateful, Window, div, prelude::*, px,
};
use tiller_client::{DropWords, FilePath, MachineNote, Page};

use crate::{
    connection::{Connection, Feed, Outcome, Watch},
    desk::Desk,
    ui::{
        controls::Controls,
        in_hand::{self, Held, Target, Verdict},
        overlays::Overlays,
        pages::{Dragged, Sending, press},
        parts::{
            icon::Glyph,
            scroll::Scrollbar,
            sight::{KeepsInSight as _, ScrollsToTheFocus, a_stop},
        },
        skin::{Gives as _, Skin},
    },
};

const NARROW_BELOW: f32 = 1000.0;
const LOW_BELOW: f32 = 640.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Page(Page),
    Overview,
    Setup,
    Editor,
    Camera,
    Parts,
}

pub struct Navigation {
    desk: Entity<Desk>,
    overlays: Entity<Overlays>,
    sending: Option<Entity<Sending>>,
    warned: Option<Warned>,
    scroll: ScrollHandle,
}

struct Warned {
    connection: Entity<Connection>,
    words: Watch<Option<String>>,
    has_lights: Watch<bool>,
}

impl Navigation {
    pub fn new(desk: Entity<Desk>, overlays: Entity<Overlays>, cx: &mut Context<Self>) -> Self {
        cx.observe(&desk, |navigation, _, cx| {
            navigation.follow_the_warnings(cx);
            cx.notify();
        })
        .detach();

        let mut navigation = Self {
            desk,
            overlays,
            sending: None,
            warned: None,
            scroll: ScrollHandle::new(),
        };

        navigation.follow_the_warnings(cx);
        navigation
    }

    pub fn send_with(&mut self, sending: Option<Entity<Sending>>, cx: &mut Context<Self>) {
        self.sending = sending;
        cx.notify();
    }

    fn follow_the_warnings(&mut self, cx: &mut Context<Self>) {
        let connection = self.desk.read(cx).connection().cloned();

        if self.warned.as_ref().map(|warned| &warned.connection) == connection.as_ref() {
            return;
        }

        if let Some(connection) = &connection {
            connection.read(cx).read_lights();
        }

        self.warned = connection.map(|connection| Warned {
            words: Watch::new(&connection, Feed::Printer, cx, MachineNote::mark),
            has_lights: Watch::new(&connection, Feed::Lights, cx, |session| {
                Page::Lights.is_offered(session)
            }),
            connection,
        });
    }

    fn mark_on(&self, page: Page) -> Option<String> {
        let warned = self.warned.as_ref().filter(|_| page == Page::Machine)?;

        warned.words.get().clone()
    }

    fn is_listed(&self, page: Page, shown: Page) -> bool {
        let has_lights = self
            .warned
            .as_ref()
            .is_some_and(|warned| *warned.has_lights.get());

        page != Page::Lights || has_lights || page == shown
    }

    pub fn width(window: &Window) -> f32 {
        if Self::is_narrow(window) { 88.0 } else { 208.0 }
    }

    pub fn is_narrow(window: &Window) -> bool {
        window.viewport_size().width < px(NARROW_BELOW)
    }

    fn taking_what_is_dropped(
        &self,
        link: Stateful<Div>,
        page: Page,
        skin: Skin,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let Some(warned) = &self.warned else {
            return link;
        };
        let target = Target::Link(page);
        let judge = {
            let connection = warned.connection.clone();

            move |held: &Held, cx: &App| {
                connection.read(cx).read(|session| match (page, held) {
                    (Page::Queue, Held::Items(items)) => Some(DropWords::queueing(session, items)),

                    (Page::Files, Held::Arrivals(arriving)) => Some(DropWords::uploading(
                        session,
                        arriving.known,
                        &FilePath::gcodes(),
                    )),

                    _ => None,
                })
            }
        };
        let is_open_to_it = in_hand::held(cx)
            .and_then(|held| judge(&held, cx))
            .is_some_and(|says| !says.is_refused);
        let verdict = in_hand::verdict_on(&target, cx);
        let has_landed = in_hand::has_landed_on(&target, cx);

        let link = link
            .when(is_open_to_it, |link| {
                link.border_dashed()
                    .border_color(Skin::tinted(skin.accent, 0.5))
                    .text_color(skin.text)
            })
            .when(verdict == Some(Verdict::Takes), |link| {
                link.border_color(skin.accent)
                    .bg(Skin::tinted(skin.accent, 0.18))
            })
            .when(verdict == Some(Verdict::Refuses), |link| {
                link.border_dashed().border_color(skin.danger)
            })
            .when(has_landed, |link| {
                link.border_color(skin.good)
                    .bg(Skin::tinted(skin.good, 0.16))
                    .text_color(skin.text)
            });

        match page {
            Page::Queue => {
                let controls = Controls {
                    connection: warned.connection.clone(),
                    overlays: self.overlays.clone(),
                };

                link.child(in_hand::takes_aim(target.clone(), judge, None))
                    .on_drop(move |Dragged(items): &Dragged, window, cx| {
                        let target = target.clone();

                        press(
                            &controls,
                            &DropWords::queue(items),
                            move |outcome, _, cx| {
                                if outcome == Outcome::Done {
                                    in_hand::land_on(target, cx);
                                }
                            },
                            window,
                            cx,
                        );
                    })
            }

            Page::Files => {
                let desk = self.desk.clone();
                let open = move |_: &mut Window, cx: &mut App| {
                    desk.update(cx, |desk, cx| desk.open_page(Page::Files, cx));
                };

                link.child(in_hand::takes_aim(
                    target.clone(),
                    judge,
                    Some(Rc::new(open)),
                ))
                .when_some(self.sending.clone(), |link, sending| {
                    link.on_drop(move |arrivals: &ExternalPaths, _, cx| {
                        let paths = arrivals.paths().to_vec();
                        let target = target.clone();

                        sending.update(cx, |_, cx| {
                            Sending::take_dropped(FilePath::gcodes(), paths, Some(target), cx);
                        });
                    })
                })
            }

            _ => link,
        }
    }

    fn link(
        &self,
        page: Page,
        form: Form,
        skin: Skin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let desk = self.desk.clone();
        let is_shown = page == desk.read(cx).page() && !desk.read(cx).overview();
        let stop = a_stop(page.slug(), window, cx);
        let mark = self.mark_on(page);
        let spoken = mark.as_ref().map_or_else(
            || page.title().to_owned(),
            |mark| format!("{}, {mark}", page.title()),
        );
        let glyph = Glyph::new(page.into()).size(px(20.0));

        let link = div()
            .id(page.slug())
            .debug_selector(|| page.slug().to_owned())
            .role(Role::Link)
            .aria_label(spoken)
            .aria_selected(is_shown)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .rounded(px(10.0))
            .cursor_pointer()
            .text_color(if is_shown { skin.text } else { skin.muted })
            .when(is_shown, |link| {
                link.bg(skin.hover).font_weight(FontWeight::SEMIBOLD)
            })
            .when(!is_shown, |link| {
                link.hover(|link| link.bg(skin.raised).text_color(skin.text))
                    .gives_when_held(skin)
            })
            .focus_visible(|link| link.border_color(skin.accent))
            .border_2()
            .border_color(skin.clear())
            .on_click(move |_, _, cx| desk.update(cx, |desk, cx| desk.open_page(page, cx)))
            .child(
                div()
                    .relative()
                    .child(if is_shown {
                        glyph.colour(skin.accent)
                    } else {
                        glyph
                    })
                    .children(mark.map(|_| warning_mark(skin))),
            )
            .keeps_in_sight(&stop);

        let link = self.taking_what_is_dropped(link, page, skin, cx);

        match form {
            Form::Wide => link
                .h(px(38.0))
                .px(px(10.0))
                .gap(px(14.0))
                .child(page.title()),

            Form::Narrow | Form::NarrowAndLow => link
                .flex_col()
                .justify_center()
                .h(px(if form == Form::Narrow { 54.0 } else { 42.0 }))
                .text_size(px(12.0))
                .line_height(px(15.0))
                .child(short_title(page)),
        }
        .into_any_element()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    Wide,
    Narrow,
    NarrowAndLow,
}

impl Form {
    fn of(window: &Window) -> Self {
        let is_low = window.viewport_size().height < px(LOW_BELOW);

        match (Navigation::is_narrow(window), is_low) {
            (false, _) => Self::Wide,
            (true, false) => Self::Narrow,
            (true, true) => Self::NarrowAndLow,
        }
    }
}

impl Render for Navigation {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let form = Form::of(window);
        let shown = self.desk.read(cx).page();

        let groups = Page::GROUPS.map(|(name, pages)| {
            let links = pages
                .iter()
                .filter(|page| self.is_listed(**page, shown))
                .map(|page| self.link(*page, form, skin, window, cx))
                .collect::<Vec<_>>();

            div()
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(if form == Form::NarrowAndLow { 0.0 } else { 2.0 }))
                .when(form == Form::Wide, |group| group.child(heading(name, skin)))
                .children(links)
        });

        let list = div()
            .id("pages")
            .role(Role::Navigation)
            .aria_label("Pages")
            .track_scroll(&self.scroll)
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .map(|list| match form {
                Form::Wide => list.gap(px(14.0)).px(px(12.0)).py(px(12.0)),
                Form::Narrow => list.gap(px(2.0)).px(px(4.0)).py(px(8.0)),
                Form::NarrowAndLow => list.px(px(4.0)).py(px(2.0)),
            })
            .children(groups);

        div()
            .relative()
            .size_full()
            .child(ScrollsToTheFocus::new(&self.scroll, list))
            .child(Scrollbar::new("pages-scrollbar", &self.scroll))
    }
}

fn heading(name: &'static str, skin: Skin) -> impl IntoElement {
    div()
        .px(px(12.0))
        .pb(px(4.0))
        .text_size(px(12.0))
        .line_height(px(17.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(skin.muted)
        .child(name)
}

fn warning_mark(skin: Skin) -> impl IntoElement {
    div()
        .debug_selector(|| "warning mark".to_owned())
        .absolute()
        .top(px(-3.0))
        .right(px(-3.0))
        .size(px(9.0))
        .rounded_full()
        .border_1()
        .border_color(skin.panel)
        .bg(skin.warning)
}

fn short_title(page: Page) -> &'static str {
    match page {
        Page::Viewer => "G-code",
        page => page.title(),
    }
}
