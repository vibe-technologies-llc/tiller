mod daemon;
mod host;
mod teller;

use std::{collections::HashMap, time::Duration};

use zbus::{Connection, OwnedVariant, connection::Builder, object_server::InterfaceRef, proxy};

use self::{
    daemon::Daemon,
    host::{WATCHER, WATCHER_PATH, Watcher},
    teller::{NOTIFICATIONS, NOTIFICATIONS_PATH, Teller},
};

const PATIENCE: Duration = Duration::from_secs(10);

type Properties = HashMap<String, OwnedVariant>;
type Layout = (i32, Properties, Vec<OwnedVariant>);

#[proxy(
    interface = "org.kde.StatusNotifierItem",
    default_path = "/StatusNotifierItem"
)]
trait Item {
    fn activate(&self, x: i32, y: i32) -> zbus::Result<()>;

    #[zbus(property(emits_changed_signal = "false"))]
    fn tool_tip(&self) -> zbus::Result<(String, Vec<(i32, i32, Vec<u8>)>, String, String)>;

    #[zbus(property(emits_changed_signal = "false"))]
    fn icon_pixmap(&self) -> zbus::Result<Vec<(i32, i32, Vec<u8>)>>;
}

#[proxy(interface = "com.canonical.dbusmenu", default_path = "/MenuBar")]
trait Menu {
    fn get_layout(
        &self,
        parent_id: i32,
        recursion_depth: i32,
        property_names: &[&str],
    ) -> zbus::Result<(u32, Layout)>;

    fn event(
        &self,
        id: i32,
        event_id: &str,
        data: &zbus::Variant<'_>,
        timestamp: u32,
    ) -> zbus::Result<()>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownNotice {
    pub id: u32,
    pub title: String,
    pub body: String,
    pub actions: Vec<String>,
    pub urgency: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownItem {
    pub headline: String,
    pub words: String,
    pub sides: Vec<i32>,
    pub entries: Vec<(i32, String, bool)>,
}

pub struct PretendDesktop {
    bus: Connection,
    daemon: Daemon,
}

impl PretendDesktop {
    pub fn start() -> Self {
        let daemon = Daemon::start();
        let bus = zbus::block_on(
            Builder::address(daemon.address())
                .method_timeout(PATIENCE)
                .build(),
        )
        .unwrap();

        Self { bus, daemon }
    }

    pub fn with_a_tray() -> Self {
        let desktop = Self::start();

        desktop.opens_a_tray();
        desktop.shows_notifications(&["actions", "body", "body-markup"]);
        desktop
    }

    pub fn address(&self) -> &str {
        self.daemon.address()
    }

    pub fn opens_a_tray(&self) {
        zbus::block_on(async {
            self.bus
                .object_server()
                .at(WATCHER_PATH, Watcher::default())
                .await
                .unwrap();
            self.bus.request_name(WATCHER).await.unwrap();
        });
    }

    pub fn closes_its_tray(&self) {
        zbus::block_on(async {
            self.bus.release_name(WATCHER).await.unwrap();
            self.bus
                .object_server()
                .remove::<Watcher, _>(WATCHER_PATH)
                .await
                .unwrap();
        });
    }

    pub fn shows_notifications(&self, abilities: &[&'static str]) {
        zbus::block_on(async {
            self.bus
                .object_server()
                .at(NOTIFICATIONS_PATH, Teller::able_to(abilities))
                .await
                .unwrap();
            self.bus.request_name(NOTIFICATIONS).await.unwrap();
        });
    }

    pub fn notices(&self) -> Vec<ShownNotice> {
        zbus::block_on(async { self.teller().await.get().await.shown.clone() })
    }

    pub fn presses_the_notice(&self, id: u32) {
        zbus::block_on(async {
            let teller = self.teller().await;

            Teller::action_invoked(teller.signal_emitter(), id, "default")
                .await
                .unwrap();
        });
    }

    pub fn item(&self) -> Option<ShownItem> {
        zbus::block_on(async {
            let owner = self.items_owner().await?;
            let item = ItemProxy::builder(&self.bus)
                .destination(owner.clone())
                .build()
                .await
                .unwrap();
            let (_, _, headline, words) = item.tool_tip().await.ok()?;
            let pictures = item.icon_pixmap().await.ok()?;
            let (_, (_, _, children)) = self.menu(owner).await.get_layout(0, -1, &[]).await.ok()?;

            Some(ShownItem {
                headline,
                words,
                sides: pictures.iter().map(|picture| picture.0).collect(),
                entries: children.into_iter().filter_map(entry_of).collect(),
            })
        })
    }

    pub fn presses_the_icon(&self) {
        zbus::block_on(async {
            let owner = self.items_owner().await.unwrap();
            let item = ItemProxy::builder(&self.bus)
                .destination(owner)
                .build()
                .await
                .unwrap();

            item.activate(0, 0).await.unwrap();
        });
    }

    pub fn chooses(&self, label: &str) {
        let item = self.item().unwrap();
        let (id, _, _) = item
            .entries
            .iter()
            .find(|(_, known, _)| known == label)
            .unwrap_or_else(|| panic!("no entry {label} among {:?}", item.entries));

        self.chooses_the_entry(*id);
    }

    pub fn chooses_the_entry(&self, id: i32) {
        zbus::block_on(async {
            let owner = self.items_owner().await.unwrap();

            self.menu(owner)
                .await
                .event(id, "clicked", &zbus::Variant::from(0), 0)
                .await
                .unwrap();
        });
    }

    async fn teller(&self) -> InterfaceRef<Teller> {
        self.bus
            .object_server()
            .interface(NOTIFICATIONS_PATH)
            .await
            .unwrap()
    }

    async fn items_owner(&self) -> Option<String> {
        let watcher = self
            .bus
            .object_server()
            .interface::<_, Watcher>(WATCHER_PATH)
            .await
            .ok()?;
        let service = watcher.get().await.items.last().cloned()?;
        let names = zbus::fdo::DBusProxy::new(&self.bus).await.unwrap();

        let is_there = names
            .name_has_owner(service.as_str().try_into().unwrap())
            .await
            .unwrap();

        is_there.then_some(service)
    }

    async fn menu(&self, owner: String) -> MenuProxy<'static> {
        MenuProxy::builder(&self.bus)
            .destination(owner)
            .build()
            .await
            .unwrap()
    }
}

fn entry_of(child: OwnedVariant) -> Option<(i32, String, bool)> {
    let (id, mut properties, _): Layout = child.try_into().ok()?;
    let label = properties.remove("label")?.try_into().ok()?;
    let is_enabled = properties.remove("enabled")?.try_into().ok()?;

    Some((id, label, is_enabled))
}
