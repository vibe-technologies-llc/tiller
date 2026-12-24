use std::sync::Arc;

use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

use crate::{
    Badge, Bus, EntryId, Face, MenuLine, Notice, OnEvent, Painted, TrayError, TrayEvent,
    words::{cut, without_mnemonics},
};

const LONGEST_TOOLTIP: usize = 120;
const MNEMONIC: char = '&';
const SIDE: u8 = if cfg!(target_os = "macos") { 44 } else { 32 };
const ID: &str = "tiller";
const PAINTED: Painted = if cfg!(target_os = "macos") {
    Painted::AsAnOutline
} else {
    Painted::InColour
};

pub struct Tray {
    icon: Option<TrayIcon>,
    shown: Option<Face>,
    on_event: Arc<OnEvent>,
}

impl Tray {
    pub fn open(_bus: Bus, on_event: OnEvent) -> Result<Self, TrayError> {
        let on_event = Arc::new(on_event);
        let of_the_menu = Arc::clone(&on_event);
        let of_the_icon = Arc::clone(&on_event);

        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            if let Ok(id) = event.id.0.parse() {
                of_the_menu(TrayEvent::Chosen(EntryId(id)));
            }
        })));
        TrayIconEvent::set_event_handler(Some(move |event| {
            if !cfg!(target_os = "macos") && is_a_press(&event) {
                of_the_icon(TrayEvent::Activated);
            }
        }));

        Ok(Self {
            icon: None,
            shown: None,
            on_event,
        })
    }

    #[allow(clippy::unused_self)]
    pub fn tell(&self, notice: Notice) -> Option<Notice> {
        Some(notice)
    }

    pub fn show(&mut self, face: Option<Face>) -> Result<(), TrayError> {
        let Some(face) = face else {
            self.shown = None;

            if self.icon.take().is_some() {
                (self.on_event)(TrayEvent::Disappeared);
            }

            return Ok(());
        };

        if let (Some(icon), Some(shown)) = (&self.icon, &self.shown) {
            if shown.badge != face.badge {
                renew(icon, painted(&face.badge)?).map_err(TrayError::NotTaken)?;
            }

            if (&shown.headline, &shown.words) != (&face.headline, &face.words) {
                icon.set_tooltip(Some(tooltip(&face)))
                    .map_err(TrayError::NotTaken)?;
            }

            if shown.beside != face.beside {
                icon.set_title(Some(&face.beside));
            }

            if shown.menu != face.menu {
                icon.set_menu(Some(Box::new(menu(&face.menu)?)));
            }
        } else {
            let icon = begin(painted(&face.badge)?)
                .with_tooltip(tooltip(&face))
                .with_title(&face.beside)
                .with_menu(Box::new(menu(&face.menu)?))
                .with_menu_on_left_click(cfg!(target_os = "macos"))
                .build()
                .map_err(TrayError::NotTaken)?;

            self.icon = Some(icon);
            (self.on_event)(TrayEvent::Appeared);
        }

        self.shown = Some(face);
        Ok(())
    }
}

#[cfg(target_os = "macos")]
fn begin(icon: Icon) -> TrayIconBuilder {
    TrayIconBuilder::new().with_id(ID).with_icon_templated(icon)
}

#[cfg(windows)]
fn begin(icon: Icon) -> TrayIconBuilder {
    TrayIconBuilder::new().with_id(ID).with_icon(icon)
}

#[cfg(target_os = "macos")]
fn renew(tray: &TrayIcon, icon: Icon) -> tray_icon::Result<()> {
    tray.set_icon_templated(Some(icon))
}

#[cfg(windows)]
fn renew(tray: &TrayIcon, icon: Icon) -> tray_icon::Result<()> {
    tray.set_icon(Some(icon))
}

fn is_a_press(event: &TrayIconEvent) -> bool {
    matches!(
        event,
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        }
    )
}

fn painted(badge: &Badge) -> Result<Icon, TrayError> {
    let side = u32::from(SIDE);

    Icon::from_rgba(badge.paint(SIDE, PAINTED), side, side).map_err(TrayError::BadIcon)
}

fn tooltip(face: &Face) -> String {
    let text = [&*face.headline, &*face.words]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n");

    cut(&text, LONGEST_TOOLTIP)
}

fn menu(lines: &[MenuLine]) -> Result<Menu, TrayError> {
    let menu = Menu::new();

    for line in lines {
        let item: Box<dyn IsMenuItem> = match line {
            MenuLine::Separator => Box::new(PredefinedMenuItem::separator()),

            MenuLine::Entry {
                id,
                label,
                is_enabled,
            } => Box::new(MenuItem::with_id(
                id.0.to_string(),
                without_mnemonics(label, MNEMONIC),
                *is_enabled,
                None,
            )),
        };

        menu.append(&*item).map_err(TrayError::BadMenu)?;
    }

    Ok(menu)
}
