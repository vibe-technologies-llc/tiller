mod face;
mod followed;

use std::{collections::BTreeMap, time::Duration};

use async_channel::Receiver;
use gpui::{App, Context, Entity, SystemNotification, Task};
use tiller_client::{Notice as Shown, OverviewRow, SessionError, Tiding, TidingKind};
use tiller_link::Address;
use tiller_tray::{Bus, Notice, NoticeId, Tray, TrayEvent};

use self::{
    face::{Deed, Deeds, Line, face_of},
    followed::Followed,
};
use crate::{
    clock::since_the_epoch,
    connection::Connection,
    desk::Desk,
    error::{DesktopError, tell},
    preferences::SavedPrinter,
    ui::Skin,
    window::TheWindow,
};

const NOTICES_KEPT: usize = 100;
const A_TRAY_COMES_BACK_WITHIN: Duration = Duration::from_secs(20);
const IT_STAYS: &str = "tiller is still here";
const HOW_IT_STAYS: &str = "It stays in the tray and tells you about your prints. Quit in its menu \
                            ends it, and Settings has a switch for this.";

const AN_ASSISTANT_WAITS: &str = "An assistant wanted to ask you something";
const HOW_IT_CAN_ASK: &str = "Nothing was done. Open tiller, and it can ask again.";

pub struct Herald {
    desk: Entity<Desk>,
    tray: Option<Tray>,
    is_seen: bool,
    followed: Vec<Followed>,
    deeds: Deeds,
    told: BTreeMap<NoticeId, Option<Address>>,
    last_told: u64,
    looking_again: Option<(Duration, Task<()>)>,
    waiting_for_a_tray: Option<Task<()>>,
    _events: Task<()>,
}

impl Herald {
    pub fn new(desk: Entity<Desk>, bus: Option<Bus>, cx: &mut Context<Self>) -> Self {
        let (tray, events) = bus.map(open).unzip();
        let tray = tray.and_then(|opened| match opened {
            Ok(tray) => Some(tray),

            Err(problem) => {
                tell(&DesktopError::NoTray(problem));
                None
            }
        });
        let listening = cx.spawn(async move |this, cx| {
            let Some(events) = events else {
                return;
            };

            while let Ok(event) = events.recv().await {
                if this
                    .update(cx, |herald, cx| herald.hears(event, cx))
                    .is_err()
                {
                    return;
                }
            }
        });

        cx.observe(&desk, |herald, _, cx| herald.follow_the_printers(cx))
            .detach();

        let mut herald = Self {
            desk,
            tray,
            is_seen: false,
            followed: Vec::new(),
            deeds: Deeds::default(),
            told: BTreeMap::new(),
            last_told: 0,
            looking_again: None,
            waiting_for_a_tray: None,
            _events: listening,
        };

        herald.follow_the_printers(cx);
        herald
    }

    pub fn stays_without_a_window(&self, cx: &App) -> bool {
        self.is_seen && self.desk.read(cx).background().stays_in_the_tray
    }

    pub fn wait_for_a_tray(&mut self, cx: &mut Context<Self>) -> bool {
        let may_wait = self.tray.is_some() && self.desk.read(cx).background().stays_in_the_tray;

        if !may_wait {
            return false;
        }

        if !self.is_seen {
            self.wait_for_a_tray_to_come(cx);
        }

        true
    }

    pub fn the_window_is_gone(&mut self, cx: &mut Context<Self>) {
        if self.desk.read(cx).background().said_that_it_stays {
            return;
        }

        self.desk.update(cx, |desk, cx| {
            desk.change_the_background(|background| background.said_that_it_stays = true, cx);
        });
        self.announce(
            None,
            IT_STAYS.to_owned(),
            HOW_IT_STAYS.to_owned(),
            false,
            cx,
        );
    }

    pub fn an_assistant_found_nobody(&mut self, printer: &str, cx: &mut Context<Self>) {
        if self.desk.read(cx).background().tells {
            self.announce(
                None,
                AN_ASSISTANT_WAITS.to_owned(),
                format!("It was about {printer}. {HOW_IT_CAN_ASK}"),
                false,
                cx,
            );
        }
    }

    pub fn a_notice_was_pressed(&mut self, tag: &str, cx: &mut Context<Self>) {
        if let Ok(id) = tag.parse() {
            self.hears(TrayEvent::NoticePressed(NoticeId(id)), cx);
        }
    }

    fn hears(&mut self, event: TrayEvent, cx: &mut Context<Self>) {
        match event {
            TrayEvent::Appeared => self.is_seen_now(true, cx),
            TrayEvent::Disappeared => self.is_seen_now(false, cx),
            TrayEvent::Activated => raise(cx),
            TrayEvent::Trouble(problem) => tell(&DesktopError::NoTray(problem)),

            TrayEvent::Chosen(entry) => {
                if let Some(deed) = self.deeds.named(entry).cloned() {
                    self.carry_out(deed, cx);
                }
            }

            TrayEvent::NoticePressed(id) => match self.told.get(&id).cloned().flatten() {
                Some(address) => self.open_the_window_at(address, cx),
                None => raise(cx),
            },
        }
    }

    fn is_seen_now(&mut self, is_seen: bool, cx: &mut Context<Self>) {
        self.is_seen = is_seen;
        self.desk
            .update(cx, |desk, cx| desk.learn_of_a_tray(is_seen, cx));

        if is_seen {
            self.waiting_for_a_tray = None;
        } else {
            self.wait_for_a_tray_to_come(cx);
        }

        self.follow_the_printers(cx);
    }

    fn wait_for_a_tray_to_come(&mut self, cx: &mut Context<Self>) {
        self.waiting_for_a_tray = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(A_TRAY_COMES_BACK_WITHIN)
                .await;

            let _the_app_may_be_gone = this.update(cx, |_, cx| {
                if cx.windows().is_empty() && !cfg!(target_os = "macos") {
                    raise(cx);
                }
            });
        }));
    }

    fn carry_out(&mut self, deed: Deed, cx: &mut Context<Self>) {
        match deed {
            Deed::Raise => raise(cx),
            Deed::Quit => cx.defer(TheWindow::quit),
            Deed::Open(address) => self.open_the_window_at(address, cx),
            Deed::Stop(address) => self.stop(&address, cx),
        }
    }

    fn stop(&mut self, address: &Address, cx: &mut Context<Self>) {
        let target = self
            .followed
            .iter()
            .find(|followed| followed.address() == address)
            .and_then(Followed::connection)
            .cloned();

        if let Some(connection) = target {
            connection.update(cx, |connection, cx| {
                connection.emergency_stop(cx);
            });
        } else {
            let name = self.name_of(address, cx);
            let notice = Shown::not_sent(&OverviewRow::stop(&name), &SessionError::NotConnected);

            self.announce(Some(address.clone()), notice.title, notice.words, true, cx);
        }
    }

    fn open_the_window_at(&self, address: Address, cx: &mut Context<Self>) {
        let desk = self.desk.clone();

        cx.defer(move |cx| {
            TheWindow::show(cx);
            desk.update(cx, |desk, cx| {
                let is_kept = desk
                    .printers()
                    .iter()
                    .any(|printer| printer.address.0 == address);

                if is_kept {
                    desk.show(address, cx);
                }
            });
        });
    }

    fn follow_the_printers(&mut self, cx: &mut Context<Self>) {
        let desk = self.desk.read(cx);
        let background = desk.background();
        let wants_a_tray = background.stays_in_the_tray;

        let wants_news =
            self.tray.is_some() && (background.tells || (wants_a_tray && self.is_seen));

        let printers: Vec<SavedPrinter> = if wants_news {
            desk.printers().to_vec()
        } else {
            Vec::new()
        };
        let mut before = std::mem::take(&mut self.followed);

        for printer in &printers {
            let known = before
                .iter()
                .position(|followed| followed.address() == &printer.address.0)
                .map(|index| before.swap_remove(index));
            let mut followed = known.unwrap_or_else(|| Followed::new(printer.address.0.clone()));
            let connection = self.desk.update(cx, |desk, cx| desk.follow(printer, cx));

            if let Some(tiding) = followed.move_to(connection, cx) {
                self.announce_a_tiding(&printer.address.0, tiding, cx);
            }

            self.followed.push(followed);
        }

        drop(before);

        for address in printers.into_iter().map(|printer| printer.address.0) {
            self.look_at(&address, cx);
        }

        self.look_again_in_time(cx);
        self.show_the_face(cx);
    }

    fn heard_of(&mut self, connection: &Entity<Connection>, cx: &mut Context<Self>) {
        let address = connection.read(cx).address().clone();
        let is_the_one_followed = self.followed.iter().any(|followed| {
            followed.address() == &address && followed.connection() == Some(connection)
        });

        if is_the_one_followed {
            self.look_at(&address, cx);
            self.look_again_in_time(cx);
            self.show_the_face(cx);
        }
    }

    fn look_at(&mut self, address: &Address, cx: &mut Context<Self>) {
        let now = since_the_epoch();
        let tiding = self
            .followed
            .iter_mut()
            .find(|followed| followed.address() == address)
            .and_then(|followed| followed.look(now, cx));

        if let Some(tiding) = tiding {
            self.announce_a_tiding(address, tiding, cx);
        }
    }

    fn look_again_in_time(&mut self, cx: &mut Context<Self>) {
        let next = self
            .followed
            .iter()
            .filter_map(Followed::look_again_at)
            .min();
        let is_waited_for = self.looking_again.as_ref().map(|(at, _)| *at) == next;

        if is_waited_for {
            return;
        }

        self.looking_again = next.map(|at| {
            let wait = at.saturating_sub(since_the_epoch());
            let task = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;

                let _the_app_may_be_gone = this.update(cx, |herald, cx| {
                    let all = herald
                        .followed
                        .iter()
                        .map(|followed| followed.address().clone())
                        .collect::<Vec<_>>();

                    herald.looking_again = None;

                    for address in all {
                        herald.look_at(&address, cx);
                    }

                    herald.look_again_in_time(cx);
                });
            });

            (at, task)
        });
    }

    fn announce_a_tiding(&mut self, address: &Address, tiding: Tiding, cx: &mut Context<Self>) {
        let desk = self.desk.read(cx);
        let background = desk.background();

        if !background.tells || !background.is_told(tiding.kind) {
            return;
        }

        let tiding = if desk.printers().len() > 1 {
            tiding.at_printer(&self.name_of(address, cx))
        } else {
            tiding
        };
        let is_urgent = tiding.kind == TidingKind::Failed;

        self.announce(
            Some(address.clone()),
            tiding.title,
            tiding.words,
            is_urgent,
            cx,
        );
    }

    fn announce(
        &mut self,
        about: Option<Address>,
        title: String,
        words: String,
        is_urgent: bool,
        cx: &mut Context<Self>,
    ) {
        self.last_told += 1;

        let id = NoticeId(self.last_told);
        let notice = Notice {
            id,
            title,
            words,
            is_urgent,
        };

        self.told.insert(id, about);

        if self.told.len() > NOTICES_KEPT {
            self.told.pop_first();
        }

        let left_to_the_system = self.tray.as_ref().and_then(|tray| tray.tell(notice));

        if let Some(notice) = left_to_the_system {
            cx.show_system_notification(SystemNotification {
                tag: notice.id.0.to_string().into(),
                title: notice.title.into(),
                body: notice.words.into(),
                actions: Vec::new(),
            });
        }
    }

    fn a_connection_complains(
        &mut self,
        connection: &Entity<Connection>,
        notice: &Shown,
        cx: &mut Context<Self>,
    ) {
        let desk = self.desk.read(cx);
        let has_a_window = !cx.windows().is_empty();
        let is_shown = desk.connection() == Some(connection);

        let is_seen_in_the_window = has_a_window && (is_shown || desk.overview());

        if !is_seen_in_the_window {
            let address = connection.read(cx).address().clone();
            let title = format!("{} · {}", self.name_of(&address, cx), notice.title);

            self.announce(Some(address), title, notice.words.clone(), true, cx);
        }
    }

    fn show_the_face(&mut self, cx: &mut Context<Self>) {
        let desk = self.desk.read(cx);
        let is_wanted = desk.background().stays_in_the_tray;
        let Some(tray) = &mut self.tray else {
            return;
        };

        let face = is_wanted.then(|| {
            let lines = self
                .followed
                .iter()
                .map(|followed| {
                    let address = followed.address();
                    let name = desk
                        .is_known(address)
                        .map_or_else(|| address.to_string(), |known| known.name.clone());

                    Line::of(address.clone(), name, followed.state(cx))
                })
                .collect::<Vec<_>>();

            face_of(&lines, &mut self.deeds, Skin::of(cx))
        });

        if let Err(problem) = tray.show(face) {
            tell(&DesktopError::NoTray(problem));
        }
    }

    fn name_of(&self, address: &Address, cx: &App) -> String {
        self.desk
            .read(cx)
            .is_known(address)
            .map_or_else(|| address.to_string(), |known| known.name.clone())
    }
}

fn open(bus: Bus) -> (Result<Tray, tiller_tray::TrayError>, Receiver<TrayEvent>) {
    let (tell, told) = async_channel::unbounded();
    let tray = Tray::open(
        bus,
        Box::new(move |event| {
            let _the_app_may_be_gone = tell.try_send(event);
        }),
    );

    (tray, told)
}

fn raise(cx: &mut App) {
    cx.defer(TheWindow::show);
}
