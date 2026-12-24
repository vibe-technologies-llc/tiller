use std::{process, sync::Arc, time::Duration};

use async_channel::Receiver;
use futures_util::{
    StreamExt as _,
    stream::{self, BoxStream},
};
use parking_lot::Mutex;
use zbus::{Connection, connection::Builder, fdo::DBusProxy, proxy, proxy::CacheProperties};

use super::{
    Order,
    item::{ITEM_PATH, Item},
    menu::{MENU_PATH, Menu},
    notices::{NOTIFICATIONS, Notices, NotificationsProxy},
};
use crate::{Bus, Face, NoticeId, OnEvent, TrayError, TrayEvent};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const LONGEST_ANSWER: Duration = Duration::from_secs(5);

#[proxy(
    interface = "org.kde.StatusNotifierWatcher",
    default_service = "org.kde.StatusNotifierWatcher",
    default_path = "/StatusNotifierWatcher"
)]
trait Watcher {
    fn register_status_notifier_item(&self, service: &str) -> zbus::Result<()>;

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> zbus::Result<bool>;

    #[zbus(signal)]
    fn status_notifier_host_registered(&self) -> zbus::Result<()>;

    #[zbus(signal)]
    fn status_notifier_host_unregistered(&self) -> zbus::Result<()>;
}

#[derive(Default)]
pub struct Shown {
    pub face: Option<Face>,
    pub revision: u32,
}

pub type Shared = Arc<Mutex<Shown>>;

enum Happening {
    Ordered(Order),
    TheWatcherChanged,
    TheHostChanged,
    TheTellerChanged,
    Pressed(u32),
    Closed(u32),
}

pub struct Desk {
    bus: Connection,
    names: DBusProxy<'static>,
    watcher: WatcherProxy<'static>,
    notices: Notices,
    shown: Shared,
    our_name: String,
    has_our_name: bool,
    is_seen: bool,
    on_event: Arc<OnEvent>,
}

impl Desk {
    pub async fn work(
        bus: &Bus,
        orders: Receiver<Order>,
        on_event: Arc<OnEvent>,
    ) -> Result<(), TrayError> {
        let shown = Shared::default();
        let builder = match bus {
            Bus::OfTheSession => Builder::session(),
            Bus::At(address) => Builder::address(address.as_str()),
        };

        let bus = builder
            .method_timeout(LONGEST_ANSWER)
            .serve_at(
                ITEM_PATH,
                Item::showing(Arc::clone(&shown), Arc::clone(&on_event)),
            )
            .serve_at(
                MENU_PATH,
                Menu::showing(Arc::clone(&shown), Arc::clone(&on_event)),
            )
            .build()
            .await
            .map_err(TrayError::NoBus)?;
        let mut desk = Self::at(bus, shown, on_event)
            .await
            .map_err(TrayError::NoBus)?;

        let mut happenings = desk.happenings(orders).await.map_err(TrayError::NoBus)?;

        while let Some(happening) = happenings.next().await {
            let Some(happening) = happening else {
                return Ok(());
            };

            desk.follow(happening).await;
        }

        Ok(())
    }

    async fn at(
        bus: Connection,
        shown: Shared,
        on_event: Arc<OnEvent>,
    ) -> Result<Self, zbus::Error> {
        let watcher = WatcherProxy::builder(&bus)
            .cache_properties(CacheProperties::No)
            .build()
            .await?;

        Ok(Self {
            names: DBusProxy::new(&bus).await?,
            watcher,
            notices: Notices::over(&bus).await?,
            shown,
            our_name: format!("org.kde.StatusNotifierItem-{}-1", process::id()),
            has_our_name: false,
            is_seen: false,
            on_event,
            bus,
        })
    }

    async fn happenings(
        &self,
        orders: Receiver<Order>,
    ) -> Result<BoxStream<'static, Option<Happening>>, zbus::Error> {
        let watchers = self
            .names
            .receive_name_owner_changed_with_args(&[(0, WATCHER)])
            .await?;
        let tellers = self
            .names
            .receive_name_owner_changed_with_args(&[(0, NOTIFICATIONS)])
            .await?;
        let hosts_come = self
            .watcher
            .receive_status_notifier_host_registered()
            .await?;
        let hosts_go = self
            .watcher
            .receive_status_notifier_host_unregistered()
            .await?;
        let teller: &NotificationsProxy<'static> = self.notices.teller();
        let pressed = teller.receive_action_invoked().await?;
        let closed = teller.receive_notification_closed().await?;

        let ordered = orders
            .map(|order| Some(Happening::Ordered(order)))
            .chain(stream::iter([None]));

        Ok(stream::select_all([
            ordered.boxed(),
            watchers.map(|_| Some(Happening::TheWatcherChanged)).boxed(),
            tellers.map(|_| Some(Happening::TheTellerChanged)).boxed(),
            hosts_come.map(|_| Some(Happening::TheHostChanged)).boxed(),
            hosts_go.map(|_| Some(Happening::TheHostChanged)).boxed(),
            pressed
                .filter_map(async |signal| {
                    let id = signal.args().ok()?.id;

                    Some(Some(Happening::Pressed(id)))
                })
                .boxed(),
            closed
                .filter_map(async |signal| {
                    let id = signal.args().ok()?.id;

                    Some(Some(Happening::Closed(id)))
                })
                .boxed(),
        ])
        .boxed())
    }

    async fn follow(&mut self, happening: Happening) {
        let done = match happening {
            Happening::Ordered(Order::Show(face)) => {
                self.show(face).await.map_err(TrayError::NotTaken)
            }

            Happening::Ordered(Order::Tell(notice)) => {
                self.notices.tell(notice).await.map_err(TrayError::NotShown)
            }

            Happening::TheWatcherChanged => {
                self.take_our_place().await.map_err(TrayError::NotTaken)
            }

            Happening::TheHostChanged => {
                self.look_for_a_host().await;
                Ok(())
            }

            Happening::TheTellerChanged => {
                self.notices.starts_over();
                Ok(())
            }

            Happening::Pressed(id) => {
                if let Some(notice) = self.notices.was_pressed(id) {
                    self.notice_pressed(notice);
                }

                Ok(())
            }

            Happening::Closed(id) => {
                self.notices.was_closed(id);
                Ok(())
            }
        };

        if let Err(trouble) = done {
            (self.on_event)(TrayEvent::Trouble(trouble));
        }
    }

    fn notice_pressed(&self, notice: NoticeId) {
        (self.on_event)(TrayEvent::NoticePressed(notice));
    }

    async fn show(&mut self, face: Option<Face>) -> Result<(), zbus::Error> {
        let before = {
            let mut shown = self.shown.lock();

            if shown.face == face {
                return Ok(());
            }

            if shown.face.as_ref().map(|face| &face.menu) != face.as_ref().map(|face| &face.menu) {
                shown.revision = shown.revision.wrapping_add(1);
            }

            std::mem::replace(&mut shown.face, face.clone())
        };

        match (before, face) {
            (None, Some(_)) => self.take_our_place().await,
            (Some(before), Some(face)) => self.tell_what_changed(&before, &face).await,

            (_, None) => {
                if self.has_our_name {
                    self.has_our_name = false;
                    self.bus.release_name(self.our_name.as_str()).await?;
                }

                self.is_seen_now(false);
                Ok(())
            }
        }
    }

    async fn tell_what_changed(&self, before: &Face, face: &Face) -> Result<(), zbus::Error> {
        let server = self.bus.object_server();

        if before.badge != face.badge {
            let item = server.interface::<_, Item>(ITEM_PATH).await?;

            Item::new_icon(item.signal_emitter()).await?;
        }

        if (&before.headline, &before.words) != (&face.headline, &face.words) {
            let item = server.interface::<_, Item>(ITEM_PATH).await?;

            Item::new_tool_tip(item.signal_emitter()).await?;
        }

        if before.menu != face.menu {
            let menu = server.interface::<_, Menu>(MENU_PATH).await?;
            let revision = self.shown.lock().revision;

            Menu::layout_updated(menu.signal_emitter(), revision, 0).await?;
        }

        Ok(())
    }

    async fn take_our_place(&mut self) -> Result<(), zbus::Error> {
        let is_wanted = self.shown.lock().face.is_some();

        if !is_wanted || !self.names.name_has_owner(WATCHER.try_into()?).await? {
            self.is_seen_now(false);
            return Ok(());
        }

        if !self.has_our_name {
            self.bus.request_name(self.our_name.as_str()).await?;
            self.has_our_name = true;
        }

        self.watcher
            .register_status_notifier_item(&self.our_name)
            .await?;
        self.look_for_a_host().await;
        Ok(())
    }

    async fn look_for_a_host(&mut self) {
        let is_wanted = self.shown.lock().face.is_some();
        let has_host = is_wanted
            && self.has_our_name
            && self
                .watcher
                .is_status_notifier_host_registered()
                .await
                .unwrap_or(false);

        self.is_seen_now(has_host);
    }

    fn is_seen_now(&mut self, is_seen: bool) {
        if self.is_seen == is_seen {
            return;
        }

        self.is_seen = is_seen;
        (self.on_event)(if is_seen {
            TrayEvent::Appeared
        } else {
            TrayEvent::Disappeared
        });
    }
}
