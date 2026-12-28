#[cfg(test)]
mod tests;

use std::time::Duration;

use gpui::{
    AnyElement, AnyView, App, Context, Div, Entity, EntityId, FocusHandle, Focusable as _,
    FontWeight, IntoElement, KeyDownEvent, KeyUpEvent, KeystrokeEvent, Pixels, Render,
    ScrollHandle, Size, StyleRefinement, Subscription, Window, WindowBounds, div,
    linear_color_stop, linear_gradient, prelude::*, px, size,
};
use tiller_client::{CloudflareSignIn, Destination, Notice, Page, SigningIn, Switcher, format};
use tiller_link::Address;

use crate::{
    assistant::Assistant,
    clock::since_the_epoch,
    connection::{Connection, News},
    desk::{Departure, Desk, HeldBack, Sought},
    preferences::WindowSize,
    ui::{
        adding::{Adding, AddingEvent},
        asking::ask,
        assistant::AssistantAsks,
        authority::{self, ask_for_an_authority},
        banner::Banner,
        cloudflare::{ask_before_leaving_cloudflare, sign_in_at_cloudflare},
        controls::Controls,
        dialogs::{ask_before_removing, ask_for_a_name, ask_for_a_printer},
        fonts::SANS,
        frame::{RoundedAsTheWindow as _, corners, frame, is_ours, strip},
        header::Header,
        in_hand::{follows_what_is_held, let_go_at_escape},
        keys,
        navigation::{Navigation, Shown},
        now_printing::NowPrinting,
        other_address::{ask_for_the_other_address, title_of_the_other_address},
        overlays::Overlays,
        pages::PageArea,
        parts::{
            button::{Button, Look},
            empty::Empty,
            icon::{Glyph, Icon},
            menu::{Menu, MenuItem, Trigger},
            picture::Picture,
            sight::{ScrollsToTheFocus, follow_the_focus},
        },
        pressed::Pressed,
        printer_face::PrinterFace,
        showcase::Showcase,
        signing::{ask_before_signing_out, ask_for_a_key},
        skin::{Skin, is_dark_around, wear},
        switcher::{Chose, SwitcherDialog},
    },
};

pub const SMALLEST: Size<Pixels> = size(px(720.0), px(560.0));
pub const USUAL: Size<Pixels> = size(px(1280.0), px(820.0));

const APP: &str = "tiller";
const ASSISTANT_ASKS: &str = "An assistant asks";
const PICTURE_PIXELS: u32 = 240;
const WASH_HEIGHT: f32 = 460.0;
const MOST_STOPS: usize = 256;
const RESIZING_SETTLES_AFTER: Duration = Duration::from_millis(200);

pub struct Shell {
    desk: Entity<Desk>,
    assistant: Entity<Assistant>,
    assistant_asks: Entity<AssistantAsks>,
    overlays: Entity<Overlays>,
    navigation: Entity<Navigation>,
    printers: Entity<Menu>,
    following: Option<Following>,
    page: Option<Entity<PageArea>>,
    welcome: Option<Entity<Adding>>,
    welcome_scroll: ScrollHandle,
    overview: bool,
    title: String,
    root: FocusHandle,
    resizing: gpui::Task<()>,
    switcher: Option<EntityId>,
    pressed: Pressed,
}

struct Following {
    connection: Entity<Connection>,
    header: Entity<Header>,
    face: Entity<PrinterFace>,
    picture: Entity<Picture>,
    now_printing: Entity<NowPrinting>,
    _told: [Subscription; 4],
}

impl Shell {
    pub fn new(
        desk: Entity<Desk>,
        assistant: Entity<Assistant>,
        shown: Shown,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        if shown == Shown::Parts {
            desk.update(cx, Desk::show_the_parts);
        }

        let overlays = cx.new(|_| Overlays::new());
        let assistant_asks = cx.new(|cx| AssistantAsks::new(assistant.clone(), window, cx));
        let navigation = cx.new(|cx| Navigation::new(desk.clone(), overlays.clone(), cx));
        let root = cx.focus_handle();
        let named = desk.clone();
        let printers = cx.new(|cx| {
            Menu::new(
                "Printers",
                Trigger::Bare,
                move |_, cx| printer_name(&named, cx),
                window,
                cx,
            )
        });

        cx.observe_in(&desk, window, |shell, _, window, cx| {
            shell.follow(window, cx);
        })
        .detach();
        cx.observe_window_appearance(window, |shell, window, cx| {
            shell.dress(window, cx);
            cx.refresh_windows();
        })
        .detach();
        cx.observe(&overlays, |_, _, cx| cx.notify()).detach();
        cx.observe(&assistant_asks, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&desk, |shell, _, notice: &Notice, cx| {
            shell.tell(notice.clone(), cx);
        })
        .detach();
        cx.subscribe_in(
            &desk,
            window,
            |shell, _, HeldBack(departure): &HeldBack, window, cx| {
                shell.ask_before_leaving_the_text(departure.clone(), window, cx);
            },
        )
        .detach();
        window.on_window_should_close(cx, {
            let desk = desk.clone();

            move |_, cx| desk.update(cx, |desk, cx| desk.lets_go(Departure::Closing, cx))
        });
        cx.observe_window_bounds(window, Self::resized).detach();
        cx.intercept_keystrokes(let_go_at_escape).detach();

        let this_window = window.window_handle();
        let shell = cx.weak_entity();

        cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() == this_window {
                shell
                    .update(cx, |shell, cx| shell.drop_a_spent_key(event, cx))
                    .ok();
            }
        })
        .detach();
        cx.observe_window_activation(window, |shell, window, cx| {
            if window.is_window_active() {
                shell.check_now(cx);
            } else {
                shell.pressed.forget();
            }
        })
        .detach();
        cx.on_focus_lost(window, |shell, window, cx| {
            window.focus(&shell.root, cx);
        })
        .detach();

        for notice in desk.update(cx, |desk, _| desk.take_untold()) {
            overlays.update(cx, |overlays, cx| overlays.tell(notice, cx));
        }

        let opened = desk.clone();

        cx.defer(move |cx| opened.update(cx, Desk::window_opened));

        let mut shell = Self {
            desk,
            assistant,
            assistant_asks,
            overlays,
            navigation,
            printers,
            following: None,
            page: None,
            welcome: None,
            welcome_scroll: ScrollHandle::new(),
            overview: false,
            title: String::new(),
            root: root.clone(),
            resizing: gpui::Task::ready(()),
            switcher: None,
            pressed: Pressed::default(),
        };

        window.focus(&root, cx);
        shell.follow(window, cx);
        shell
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.offer_the_printers(cx);
        self.dress(window, cx);

        let desk = self.desk.read(cx);
        let connection = desk.connection().cloned();
        let has_printers = !desk.printers().is_empty();
        let shows_parts = desk.shows_parts();

        let printer = desk
            .shown()
            .filter(|_| desk.printers().len() > 1)
            .map(|printer| printer.name.clone());
        let overview = desk.overview();

        if has_printers || shows_parts {
            self.welcome = None;
        } else if self.welcome.is_none() {
            self.welcome = Some(self.welcome(window, cx));
        }

        let is_the_same = match (&self.following, &connection) {
            (Some(following), Some(connection)) => following.connection == *connection,
            (None, None) => true,
            _ => false,
        };

        self.overlays.update(cx, |overlays, cx| {
            if !is_the_same || (overview && !self.overview) {
                overlays.close_everything(window, cx);
            }

            overlays.printer = printer;
        });

        self.overview = overview;

        if !is_the_same || (shows_parts && self.page.is_none()) {
            self.follow_another(connection, window, cx);
        }

        cx.notify();
    }

    fn dress(&self, window: &Window, cx: &mut Context<Self>) {
        let theme = self.desk.read(cx).look().theme(is_dark_around(window));

        wear(&theme, cx);
    }

    fn follow_another(
        &mut self,
        connection: Option<Entity<Connection>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let controls = connection.map(|connection| Controls {
            connection,
            overlays: self.overlays.clone(),
        });
        let parts = self.desk.read(cx).shows_parts().then(|| {
            let (controls, overlays) = (controls.clone(), self.overlays.clone());

            AnyView::from(
                cx.new(|cx| Showcase::new(controls, overlays, since_the_epoch, window, cx)),
            )
        });
        let banner = controls.clone().map(|controls| {
            let desk = self.desk.clone();

            cx.new(|cx| Banner::new(desk, controls, cx))
        });

        self.page = (parts.is_some() || banner.is_some()).then(|| {
            let controls = controls.clone();

            cx.new(|cx| {
                PageArea::new(
                    &self.desk,
                    &self.assistant,
                    banner,
                    parts,
                    controls,
                    window,
                    cx,
                )
            })
        });

        let sending = self.page.as_ref().and_then(|page| page.read(cx).sending());

        self.navigation
            .update(cx, |navigation, cx| navigation.send_with(sending, cx));
        self.following = controls.map(|controls| self.follow_one(&controls, cx));
    }

    fn follow_one(&self, controls: &Controls, cx: &mut Context<Self>) -> Following {
        let connection = controls.connection.clone();
        let (desk, printers) = (self.desk.clone(), self.printers.clone());
        let assistant = self.assistant.clone();
        let refusals = cx.subscribe(&connection, |shell, _, notice: &Notice, cx| {
            shell.tell(notice.clone(), cx);
        });
        let news = cx.subscribe(&connection, |shell, _, News(news), cx| {
            shell
                .overlays
                .update(cx, |overlays, cx| overlays.tell_quietly(news.clone(), cx));
        });

        let face = cx.new(|cx| PrinterFace::new(&connection, printers, cx));
        let picture = cx.new(|cx| {
            Picture::new(
                connection.clone(),
                |session| session.known().printer.picture(PICTURE_PIXELS),
                cx,
            )
            .small()
        });
        let now_printing = cx.new(|cx| NowPrinting::new(controls, &self.desk, picture.clone(), cx));
        let repainted = cx.observe(&picture, |_, _, cx| cx.notify());
        let begun_or_ended = cx.observe(&now_printing, |_, _, cx| cx.notify());

        Following {
            header: cx.new({
                let (connection, face) = (connection.clone(), face.clone());
                let overlays = self.overlays.clone();

                |cx| Header::new(desk, assistant, connection, face, overlays, cx)
            }),
            connection,
            face,
            picture,
            now_printing,
            _told: [refusals, news, repainted, begun_or_ended],
        }
    }

    fn welcome(&self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Adding> {
        let form = cx.new(|cx| Adding::new(self.desk.clone(), false, window, cx));

        cx.subscribe_in(&form, window, |shell, _, _: &AddingEvent, window, cx| {
            window.focus(&shell.root, cx);
        })
        .detach();
        window.focus(&form.focus_handle(cx), cx);
        form
    }

    fn choices(&self, cx: &App) -> Vec<MenuItem> {
        let desk = &self.desk;
        let known = desk.read(cx);
        let shown = known.shown();

        let mut items: Vec<_> = known
            .printers()
            .iter()
            .map(|printer| {
                let desk = desk.clone();
                let address = printer.address.0.clone();

                MenuItem::new(printer.name.clone(), move |_, cx| {
                    desk.update(cx, |desk, cx| desk.show(address.clone(), cx));
                })
                .icon(Icon::Printer)
                .current(Some(printer) == shown)
            })
            .collect();

        if known.printers().len() > 1 {
            let all = desk.clone();

            items.push(
                MenuItem::new(tiller_client::OverviewRow::TITLE, move |_, cx| {
                    all.update(cx, Desk::open_overview);
                })
                .icon(Icon::Dashboard)
                .starting_a_group(),
            );
        }

        items
    }

    fn offer_the_printers(&self, cx: &mut Context<Self>) {
        let (desk, overlays) = (&self.desk, &self.overlays);
        let known = desk.read(cx);
        let shown = known.shown().cloned();

        let mut items = self.choices(cx);

        let (adding, around) = (desk.clone(), overlays.clone());

        items.push(
            MenuItem::new("Add a printer", move |window, cx| {
                ask_for_a_printer(&adding, &around, window, cx);
            })
            .icon(Icon::Plus)
            .starting_a_group(),
        );

        if let Some(shown) = shown {
            let (renaming, around, printer) = (desk.clone(), overlays.clone(), shown.clone());

            items.push(
                MenuItem::new(format!("Rename {}", shown.name), move |window, cx| {
                    ask_for_a_name(&renaming, &around, &printer, window, cx);
                })
                .icon(Icon::Pencil),
            );

            let (signing, around, printer) = (desk.clone(), overlays.clone(), shown.clone());

            items.push(if known.has_a_key_for(&shown) {
                MenuItem::new(
                    format!("{} of {}", SigningIn::SIGN_OUT, shown.name),
                    move |window, cx| {
                        ask_before_signing_out(&signing, &around, &printer, window, cx);
                    },
                )
                .icon(Icon::Key)
            } else {
                MenuItem::new(
                    format!("{} to {}", SigningIn::SIGN_IN, shown.name),
                    move |window, cx| {
                        ask_for_a_key(&signing, &around, &printer, window, cx);
                    },
                )
                .icon(Icon::Key)
            });

            let (moving, around, printer) = (desk.clone(), overlays.clone(), shown.clone());

            items.push(
                MenuItem::new(title_of_the_other_address(&shown), move |window, cx| {
                    ask_for_the_other_address(&moving, &around, &printer, window, cx);
                })
                .icon(Icon::Machine),
            );

            if shown.at_home().is_some_and(Address::is_secure) || shown.authority.is_some() {
                let (trusting, around, printer) = (desk.clone(), overlays.clone(), shown.clone());

                items.push(
                    MenuItem::new(authority::TITLE, move |window, cx| {
                        ask_for_an_authority(&trusting, &around, &printer, window, cx);
                    })
                    .icon(Icon::Key),
                );
            }

            if shown.outside().is_some() {
                let (signing, around, printer) = (desk.clone(), overlays.clone(), shown.clone());
                let has_a_pass = known.has_a_pass_for(&shown);
                let label = if has_a_pass {
                    CloudflareSignIn::SIGN_OUT
                } else {
                    CloudflareSignIn::SIGN_IN
                };

                items.push(
                    MenuItem::new(label, move |window, cx| {
                        if has_a_pass {
                            ask_before_leaving_cloudflare(&signing, &around, &printer, window, cx);
                        } else {
                            sign_in_at_cloudflare(&signing, &around, &printer, window, cx);
                        }
                    })
                    .icon(Icon::Key),
                );
            }

            let (removing, around, printer) = (desk.clone(), overlays.clone(), shown.clone());

            items.push(
                MenuItem::new(format!("Remove {}", shown.name), move |window, cx| {
                    ask_before_removing(&removing, &around, &printer, window, cx);
                })
                .icon(Icon::Bin),
            );
        }

        self.printers.update(cx, |menu, cx| menu.offer(items, cx));
    }

    fn tell(&self, notice: Notice, cx: &mut Context<Self>) {
        self.overlays
            .update(cx, |overlays, cx| overlays.tell(notice, cx));
    }

    fn ask_before_leaving_the_text(
        &self,
        departure: Departure,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let editing = self.desk.read(cx).editing();
        let Some(question) = editing.and_then(|editing| editing.read(cx).editor().leaving()) else {
            return;
        };

        let desk = self.desk.clone();
        let on_answer = move |is_agreed, window: &mut Window, cx: &mut App| {
            if is_agreed {
                desk.update(cx, |desk, cx| desk.depart(departure.clone(), cx));

                match departure {
                    Departure::Closing => window.remove_window(),
                    Departure::Quitting => cx.quit(),
                    _ => {}
                }
            }
        };

        ask(question, &self.overlays, on_answer, window, cx);
    }

    fn close_the_window(&self, window: &mut Window, cx: &mut Context<Self>) {
        let may_close = self
            .desk
            .update(cx, |desk, cx| desk.lets_go(Departure::Closing, cx));

        if may_close {
            window.remove_window();
        }
    }

    #[cfg(test)]
    fn controls(&self) -> Option<Controls> {
        self.following.as_ref().map(|following| Controls {
            connection: following.connection.clone(),
            overlays: self.overlays.clone(),
        })
    }

    fn drop_a_spent_key(&mut self, event: &KeystrokeEvent, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;

        if keys::is_the_stop_key(keystroke) || keystroke.is_modifier_key() {
            return;
        }

        if self
            .pressed
            .goes_down(&keystroke.key, cx.background_executor().now())
        {
            cx.stop_propagation();
        }
    }

    fn let_go_of_a_key(&mut self, event: &KeyUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.pressed
            .goes_up(&event.keystroke.key, cx.background_executor().now());
    }

    fn spend_the_key_down(&mut self, cx: &Context<Self>) {
        self.pressed.spend(cx.background_executor().now());
    }

    fn watch_for_the_keys(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if keys::is_the_stop_key(&event.keystroke) {
            if !event.is_held {
                self.desk.update(cx, |desk, cx| desk.emergency_stop(cx));
            }

            cx.stop_propagation();
            return;
        }

        if self.pressed.is_spent(&event.keystroke.key) {
            cx.stop_propagation();
            return;
        }

        if keys::is_the_switch_key(&event.keystroke, cx.platform_info().os) {
            if !event.is_held {
                self.switch(window, cx);

                if !event.keystroke.modifiers.platform {
                    self.spend_the_key_down(cx);
                }
            }

            cx.stop_propagation();
        }
    }

    fn switch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_open = self
            .switcher
            .is_some_and(|open| self.overlays.read(cx).is_showing(open));

        if is_open {
            self.overlays
                .update(cx, |overlays, cx| overlays.close(window, cx));
            return;
        }

        let is_covered =
            self.overlays.read(cx).is_open() || self.assistant.read(cx).asking().is_some();

        if is_covered {
            return;
        }

        let (Some(following), Some(page)) = (&self.following, &self.page) else {
            return;
        };

        let here = page.read(cx).place(cx);
        let connection = following.connection.clone();
        let desk = self.desk.clone();

        let dialog = cx.new(|cx| SwitcherDialog::new(&desk, &connection, here, window, cx));
        let first = dialog.read(cx).first_focus(cx);

        cx.subscribe_in(
            &dialog,
            window,
            |shell, _, Chose(destination), window, cx| {
                shell.go_to(destination.clone(), window, cx);
            },
        )
        .detach();

        self.switcher = Some(dialog.entity_id());
        self.overlays.update(cx, |overlays, cx| {
            overlays.open(Switcher::TITLE, dialog, &first, window, cx);
        });
    }

    fn go_to(&mut self, destination: Destination, window: &mut Window, cx: &mut Context<Self>) {
        self.spend_the_key_down(cx);
        self.overlays
            .update(cx, |overlays, cx| overlays.close(window, cx));

        let is_the_files = destination == Destination::Page(Page::Files);

        self.desk.update(cx, |desk, cx| match destination {
            Destination::Page(page) => desk.open_page(page, cx),
            Destination::AllPrinters => desk.open_overview(cx),
            Destination::KlipperSetup => desk.open_the_setup(cx),
            Destination::Camera(uid) => desk.open_a_camera(&uid, cx),
            Destination::File(path) => desk.seek(Sought::File(path), cx),
            Destination::Toolpaths(path) => desk.seek(Sought::Toolpaths(path), cx),

            Destination::Printer(key) => {
                let address = desk
                    .printers()
                    .iter()
                    .map(|printer| &printer.address.0)
                    .find(|address| address.to_string() == key)
                    .cloned();

                if let Some(address) = address {
                    desk.show(address, cx);
                }
            }
        });

        if let Some(page) = self.page.as_ref().filter(|_| is_the_files) {
            page.update(cx, |page, cx| page.show_the_list_of_files(window, cx));
        }
    }

    fn check_now(&self, cx: &Context<Self>) {
        if let Some(following) = &self.following {
            following.connection.read(cx).check_now();
        }
    }

    fn resized(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();

        let (bounds, is_maximised) = match window.window_bounds() {
            WindowBounds::Windowed(bounds) => (bounds, false),
            WindowBounds::Maximized(bounds) => (bounds, true),
            WindowBounds::Fullscreen(_) => return,
        };

        let resized = WindowSize {
            width: bounds.size.width.into(),
            height: bounds.size.height.into(),
            is_maximised,
        };

        self.resizing = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(RESIZING_SETTLES_AFTER).await;

            let _the_window_may_be_gone = this.update(cx, |shell, cx| {
                shell
                    .desk
                    .update(cx, |desk, cx| desk.window_resized(resized, cx));
            });
        });
    }

    fn move_focus(&self, is_forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        for _ in 0..MOST_STOPS {
            if is_forward {
                window.focus_next(cx);
            } else {
                window.focus_prev(cx);
            }

            let overlays = self.overlays.read(cx);
            let is_in_the_header = self.following.as_ref().is_some_and(|following| {
                following.header.read(cx).focus.contains_focused(window, cx)
                    || following.face.read(cx).focus.contains_focused(window, cx)
            });

            let is_with_the_assistant = self.assistant_asks.read(cx).holds_focus(window);

            if !overlays.is_open()
                || overlays.holds_focus(window, cx)
                || is_in_the_header
                || is_with_the_assistant
            {
                return;
            }
        }
    }

    fn dismiss_the_dialog(
        &mut self,
        _: &keys::Dismiss,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .switcher
            .is_some_and(|open| self.overlays.read(cx).is_showing(open))
        {
            self.spend_the_key_down(cx);
        }

        if self.overlays.read(cx).is_open() {
            self.overlays
                .update(cx, |overlays, cx| overlays.close(window, cx));
        } else {
            cx.propagate();
        }
    }

    fn titled(&mut self, window: &mut Window, cx: &Context<Self>) {
        let name = self
            .desk
            .read(cx)
            .shown()
            .map_or(APP, |printer| &printer.name);
        let title = match &self.following {
            Some(following) => following
                .connection
                .read(cx)
                .read(|session| session.title(name)),
            None => APP.to_owned(),
        };
        let title = match self.assistant.read(cx).asking() {
            Some(asking) => format!("{ASSISTANT_ASKS} · {}", asking.printer),
            None => title,
        };

        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }
    }

    fn first_start(form: &Entity<Adding>, scroll: &ScrollHandle, skin: Skin) -> AnyElement {
        let welcome = div()
            .id("welcome")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(scroll)
            .flex()
            .flex_col()
            .items_center()
            .p(px(24.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .my_auto()
                    .gap(px(12.0))
                    .w_full()
                    .max_w(px(480.0))
                    .child(Glyph::new(Icon::Printer).size(px(32.0)).colour(skin.accent))
                    .child(
                        div()
                            .text_size(px(22.0))
                            .line_height(px(29.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Where is your printer?"),
                    )
                    .child(div().text_color(skin.muted).pb(px(8.0)).child(
                        "tiller needs the address of the computer that runs Klipper, the same one \
                         you would open in a browser. tillerd or Moonraker has to run there.",
                    ))
                    .child(form.clone()),
            );

        ScrollsToTheFocus::new(scroll, welcome).into_any_element()
    }

    fn not_started(&self, cx: &Context<Self>) -> AnyElement {
        let desk = self.desk.clone();
        let words = desk
            .read(cx)
            .problem()
            .map_or_default(|problem| format::sentence(&problem.to_string()));

        div()
            .size_full()
            .p(px(24.0))
            .child(
                Empty::new(Icon::Warning, "The connection could not be started", words).child(
                    Button::new("start-again", "Try again")
                        .look(Look::Primary)
                        .on_press(move |_, cx| desk.update(cx, Desk::connect)),
                ),
            )
            .into_any_element()
    }

    fn shows_the_print_below(&self, cx: &App) -> bool {
        let desk = self.desk.read(cx);
        let is_on_its_own_page = desk.page() == Page::Dashboard
            && !desk.is_setting_klipper_up()
            && desk.camera_set_up().is_none()
            && desk.editing().is_none();

        !desk.overview()
            && !desk.shows_parts()
            && !is_on_its_own_page
            && self
                .following
                .as_ref()
                .is_some_and(|following| following.now_printing.read(cx).has_a_print())
    }

    fn wash(&self, skin: Skin, window: &Window, cx: &App) -> Option<Div> {
        let following = self.following.as_ref()?;
        let tint = following.picture.read(cx).tint()?;

        (!self.overview).then(|| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(WASH_HEIGHT))
                .rounded_tr(corners(window).top_right)
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(skin.wash(tint), 0.0),
                    linear_color_stop(skin.ground, 1.0),
                ))
        })
    }

    fn sidebar(&self, skin: Skin, window: &Window) -> Div {
        let whole = StyleRefinement::default().size_full();
        let face = self
            .following
            .as_ref()
            .filter(|_| !Navigation::is_narrow(window))
            .map(|following| {
                div()
                    .flex_none()
                    .h(px(Header::HEIGHT))
                    .px(px(12.0))
                    .pt(px(10.0))
                    .child(following.face.clone())
            });

        div()
            .flex()
            .flex_col()
            .flex_none()
            .h_full()
            .w(px(Navigation::width(window)))
            .rounded_corners(corners(window))
            .rounded_tr_none()
            .rounded_br_none()
            .bg(skin.panel)
            .children(face)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(AnyView::from(self.navigation.clone()).cached(whole)),
            )
    }

    fn dialog(&self, skin: Skin, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let dialog = self.overlays.update(cx, |overlays, cx| {
            overlays.dialog(cx).map(IntoElement::into_any_element)
        })?;
        let corners = corners(window);

        Some(
            div()
                .absolute()
                .top(px(Header::HEIGHT))
                .bottom_0()
                .left_0()
                .right_0()
                .occlude()
                .bg(skin.backdrop())
                .rounded_bl(corners.bottom_left)
                .rounded_br(corners.bottom_right)
                .child(dialog),
        )
    }

    fn around(
        &self,
        page: &Entity<PageArea>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let skin = Skin::of(cx);
        let whole = StyleRefinement::default().size_full();
        let following = self.following.as_ref();
        let bar = following
            .filter(|_| self.shows_the_print_below(cx))
            .map(|following| following.now_printing.clone());

        let main = div()
            .relative()
            .flex()
            .flex_1()
            .flex_col()
            .min_w_0()
            .h_full()
            .children(self.wash(skin, window, cx))
            .children(following.map(|following| following.header.clone()))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(AnyView::from(page.clone()).cached(whole)),
            );

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.sidebar(skin, window))
                    .child(main),
            )
            .children(bar)
            .children(self.dialog(skin, window, cx))
            .into_any_element()
    }

    fn alone(&self, content: AnyElement, skin: Skin, window: &Window) -> AnyElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .children(strip(self.title.clone().into(), window, skin))
            .child(div().flex_1().min_h_0().child(content))
            .into_any_element()
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.titled(window, cx);
        follow_the_focus(window, cx);

        let skin = Skin::of(cx);
        let content = match (&self.welcome, &self.page) {
            (Some(form), _) => {
                let form = Self::first_start(form, &self.welcome_scroll, skin);

                self.alone(form, skin, window)
            }

            (None, Some(page)) => self.around(page, window, cx),
            (None, None) => self.alone(self.not_started(cx), skin, window),
        };
        let below = if self.shows_the_print_below(cx) {
            NowPrinting::HEIGHT
        } else {
            0.0
        };

        let content = div()
            .relative()
            .size_full()
            .child(content)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .bottom(px(below))
                    .child(self.overlays.clone())
                    .child(self.assistant_asks.clone()),
            )
            .into_any_element();

        follows_what_is_held(frame(content, window, cx))
            .when(!is_ours(window), |frame| frame.bg(skin.ground))
            .track_focus(&self.root)
            .capture_key_down(cx.listener(Self::watch_for_the_keys))
            .capture_key_up(cx.listener(Self::let_go_of_a_key))
            .text_color(skin.text)
            .font_family(SANS)
            .text_size(px(14.0))
            .line_height(px(21.0))
            .on_action(cx.listener(|shell, _: &keys::CloseWindow, window, cx| {
                shell.close_the_window(window, cx);
            }))
            .on_action(cx.listener(|shell, _: &keys::FocusNext, window, cx| {
                shell.move_focus(true, window, cx);
            }))
            .on_action(cx.listener(|shell, _: &keys::FocusPrevious, window, cx| {
                shell.move_focus(false, window, cx);
            }))
            .on_action(cx.listener(Self::dismiss_the_dialog))
            .on_action(cx.listener(|shell, _: &keys::OpenSwitcher, window, cx| {
                shell.switch(window, cx);
            }))
    }
}

fn printer_name(desk: &Entity<Desk>, cx: &gpui::App) -> AnyElement {
    let name = desk
        .read(cx)
        .shown()
        .map_or_default(|printer| printer.name.clone());

    div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .min_w_0()
        .h(px(30.0))
        .px(px(8.0))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(17.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(name),
        )
        .child(Glyph::new(Icon::Down).size(px(16.0)))
        .into_any_element()
}
