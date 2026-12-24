use std::collections::HashMap;

use zbus::{Connection, Variant, proxy, proxy::CacheProperties};

use crate::{
    Notice, NoticeId,
    words::{LONGEST_TITLE, LONGEST_WORDS, as_markup, cut},
};

pub const NOTIFICATIONS: &str = "org.freedesktop.Notifications";
const APP: &str = "tiller";
const NOTHING_REPLACED: u32 = 0;
const AS_LONG_AS_THE_DESKTOP_LIKES: i32 = -1;
const NORMAL: u8 = 1;
const CRITICAL: u8 = 2;

#[proxy(
    interface = "org.freedesktop.Notifications",
    default_service = "org.freedesktop.Notifications",
    default_path = "/org/freedesktop/Notifications"
)]
pub trait Notifications {
    fn get_capabilities(&self) -> zbus::Result<Vec<String>>;

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: &[&str],
        hints: HashMap<&str, Variant<'_>>,
        expire_timeout: i32,
    ) -> zbus::Result<u32>;

    #[zbus(signal)]
    fn action_invoked(&self, id: u32, action_key: String) -> zbus::Result<()>;

    #[zbus(signal)]
    fn notification_closed(&self, id: u32, reason: u32) -> zbus::Result<()>;
}

#[derive(Clone, Copy)]
struct Abilities {
    reads_markup: bool,
    has_actions: bool,
}

pub struct Notices {
    teller: NotificationsProxy<'static>,
    abilities: Option<Abilities>,
    standing: HashMap<u32, NoticeId>,
}

impl Notices {
    pub async fn over(bus: &Connection) -> Result<Self, zbus::Error> {
        Ok(Self {
            teller: NotificationsProxy::builder(bus)
                .cache_properties(CacheProperties::No)
                .build()
                .await?,
            abilities: None,
            standing: HashMap::new(),
        })
    }

    pub fn teller(&self) -> &NotificationsProxy<'static> {
        &self.teller
    }

    pub fn starts_over(&mut self) {
        self.abilities = None;
        self.standing.clear();
    }

    pub fn was_pressed(&mut self, id: u32) -> Option<NoticeId> {
        self.standing.get(&id).copied()
    }

    pub fn was_closed(&mut self, id: u32) {
        self.standing.remove(&id);
    }

    pub async fn tell(&mut self, notice: Notice) -> Result<(), zbus::Error> {
        let abilities = self.abilities().await?;
        let words = cut(&notice.words, LONGEST_WORDS);

        let body = if abilities.reads_markup {
            as_markup(&words)
        } else {
            words
        };
        let actions: &[&str] = if abilities.has_actions {
            &["default", "Open"]
        } else {
            &[]
        };
        let urgency = if notice.is_urgent { CRITICAL } else { NORMAL };
        let hints = HashMap::from([
            ("urgency", Variant::from(urgency)),
            ("desktop-entry", Variant::from(APP)),
        ]);

        let id = self
            .teller
            .notify(
                APP,
                NOTHING_REPLACED,
                APP,
                &cut(&notice.title, LONGEST_TITLE),
                &body,
                actions,
                hints,
                AS_LONG_AS_THE_DESKTOP_LIKES,
            )
            .await?;

        self.standing.insert(id, notice.id);
        Ok(())
    }

    async fn abilities(&mut self) -> Result<Abilities, zbus::Error> {
        if let Some(known) = self.abilities {
            return Ok(known);
        }

        let told = self.teller.get_capabilities().await?;
        let has = |ability: &str| told.iter().any(|known| known == ability);
        let abilities = Abilities {
            reads_markup: has("body-markup"),
            has_actions: has("actions"),
        };

        self.abilities = Some(abilities);
        Ok(abilities)
    }
}
