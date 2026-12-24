use leptos::{ev, prelude::*};
use tiller_client::{FilePath, Page};
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::{Element, MouseEvent};

const HOME: &str = "/";
const SETUP: &str = "setup";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    Page(Page),
    Print(String),
    Folder(FilePath),
    File(FilePath),
    View(FilePath),
    Setup,
    Camera(String),
    #[cfg(debug_assertions)]
    Parts,
    Unknown,
}

#[derive(Clone, Copy)]
pub struct Router(RwSignal<Route>);

impl Route {
    pub fn of(path: &str) -> Self {
        let slug = path.trim_matches('/');

        #[cfg(debug_assertions)]
        if slug == "parts" {
            return Self::Parts;
        }

        if slug == SETUP {
            return Self::Setup;
        }

        if let Some((folder, id)) = slug.split_once('/')
            && folder == Page::History.slug()
            && !id.contains('/')
        {
            return Self::Print(id.to_owned());
        }

        if let Some((page, uid)) = slug.split_once('/')
            && page == Page::Cameras.slug()
            && !uid.contains('/')
        {
            return Self::Camera(uid.to_owned());
        }

        if let Some((page, address)) = slug.split_once('/')
            && page == Page::Files.slug()
        {
            let is_a_folder = path.ends_with('/') || !address.contains('/');

            return match FilePath::from_an_address(address) {
                Some(folder) if is_a_folder => Self::Folder(folder),
                Some(file) => Self::File(file),
                None => Self::Unknown,
            };
        }

        if let Some((page, address)) = slug.split_once('/')
            && page == Page::Viewer.slug()
        {
            return FilePath::from_an_address(address)
                .filter(FilePath::has_toolpaths)
                .map_or(Self::Unknown, Self::View);
        }

        if slug.is_empty() {
            Self::Page(Page::default())
        } else {
            Page::from_slug(slug).map_or(Self::Unknown, Self::Page)
        }
    }

    pub fn path_to(page: Page) -> String {
        if page == Page::default() {
            HOME.to_owned()
        } else {
            format!("/{}", page.slug())
        }
    }

    pub fn path_to_print(id: &str) -> String {
        format!("{}/{id}", Self::path_to(Page::History))
    }

    pub fn path_to_the_setup() -> String {
        format!("/{SETUP}")
    }

    pub fn path_to_camera(uid: &str) -> String {
        format!("{}/{uid}", Self::path_to(Page::Cameras))
    }

    pub fn path_to_folder(folder: &FilePath) -> String {
        if *folder == FilePath::default() {
            Self::path_to(Page::Files)
        } else {
            format!("{}/{}/", Self::path_to(Page::Files), folder.as_an_address())
        }
    }

    pub fn path_to_file(file: &FilePath) -> String {
        format!("{}/{}", Self::path_to(Page::Files), file.as_an_address())
    }

    pub fn path_to_view(file: &FilePath) -> String {
        format!("{}/{}", Self::path_to(Page::Viewer), file.as_an_address())
    }

    pub fn open_folder(&self) -> Option<FilePath> {
        match self {
            Self::Page(Page::Files) => Some(FilePath::default()),
            Self::Folder(folder) => Some(folder.clone()),
            _ => None,
        }
    }

    fn page(&self) -> Option<Page> {
        match self {
            Self::Page(page) => Some(*page),
            Self::Print(_) => Some(Page::History),
            Self::Folder(_) | Self::File(_) => Some(Page::Files),
            Self::View(_) => Some(Page::Viewer),
            Self::Setup => Some(Page::Machine),
            Self::Camera(_) => Some(Page::Cameras),
            #[cfg(debug_assertions)]
            Self::Parts => None,
            Self::Unknown => None,
        }
    }
}

impl Router {
    pub fn start() -> Self {
        let router = Self(RwSignal::new(here()));

        let clicks = window_event_listener(ev::click, move |event| {
            if let Some(path) = path_to_follow(&event) {
                event.prevent_default();
                router.go(&path);
            }
        });
        let moves = window_event_listener(ev::popstate, move |_| router.0.set(here()));

        on_cleanup(move || {
            clicks.remove();
            moves.remove();
        });

        router
    }

    pub fn route(self) -> Route {
        self.0.get()
    }

    pub fn route_untracked(self) -> Route {
        self.0.get_untracked()
    }

    pub fn is_at(self, page: Page) -> bool {
        self.0.with(Route::page) == Some(page)
    }

    pub fn go(self, path: &str) {
        let is_somewhere_else = location()
            .pathname()
            .is_ok_and(|current| current.as_str() != path);

        if is_somewhere_else && let Ok(history) = window().history() {
            let _the_page_changes_either_way =
                history.push_state_with_url(&JsValue::NULL, "", Some(path));
        }

        self.0.set(Route::of(path));
    }

    pub fn go_instead(self, path: &str) {
        if let Ok(history) = window().history() {
            let _the_page_changes_either_way =
                history.replace_state_with_url(&JsValue::NULL, "", Some(path));
        }

        self.0.set(Route::of(path));
    }
}

fn here() -> Route {
    location()
        .pathname()
        .map_or(Route::Unknown, |path| Route::of(&path))
}

fn path_to_follow(event: &MouseEvent) -> Option<String> {
    let has_modifier = event.ctrl_key() || event.meta_key() || event.shift_key() || event.alt_key();

    if event.default_prevented() || event.button() != 0 || has_modifier {
        return None;
    }

    let target: Element = event.target()?.dyn_into().ok()?;
    let link = target.closest("a[href]").ok()??;
    let path = link.get_attribute("href")?;

    (path.starts_with('/') && Route::of(&path) != Route::Unknown).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_has_a_path_of_its_own_that_leads_back_to_it() {
        for page in Page::ALL {
            assert_eq!(Route::of(&Route::path_to(page)), Route::Page(page));
        }

        assert_eq!(Route::of("/dashboard"), Route::Page(Page::Dashboard));
        assert_eq!(Route::of("/console/"), Route::Page(Page::Console));
    }

    #[test]
    fn a_print_has_an_address_of_its_own_on_the_page_of_the_history() {
        let route = Route::of(&Route::path_to_print("00002A"));

        assert_eq!(route, Route::Print("00002A".to_owned()));
        assert_eq!(route.page(), Some(Page::History));
        assert_eq!(Route::of("/history/00002A/more"), Route::Unknown);
        assert_eq!(Route::of("/history/"), Route::Page(Page::History));
    }

    #[test]
    fn the_settings_of_a_camera_have_an_address_of_their_own() {
        let route = Route::of(&Route::path_to_camera("5f0c-11"));

        assert_eq!(route, Route::Camera("5f0c-11".to_owned()));
        assert_eq!(route.page(), Some(Page::Cameras));
        assert_eq!(Route::of("/cameras/"), Route::Page(Page::Cameras));
        assert_eq!(Route::of("/cameras/a/b"), Route::Unknown);
    }

    #[test]
    fn setting_up_klipper_has_an_address_away_from_the_ones_of_the_api_below_machine() {
        let route = Route::of(&Route::path_to_the_setup());

        assert_eq!(route, Route::Setup);
        assert_eq!(route.page(), Some(Page::Machine));
        assert_eq!(Route::of("/machine/setup"), Route::Unknown);
    }

    #[test]
    fn the_toolpaths_of_a_file_have_an_address_of_their_own() {
        let file = FilePath::of_a_gcode("50% ł/a b?.gcode").unwrap();

        let route = Route::of(&Route::path_to_view(&file));

        assert_eq!(route, Route::View(file));
        assert_eq!(route.page(), Some(Page::Viewer));
        assert_eq!(Route::of("/viewer"), Route::Page(Page::Viewer));
        assert_eq!(Route::of("/viewer/config/printer.cfg"), Route::Unknown);
    }

    #[test]
    fn what_the_server_serves_itself_is_left_to_the_browser() {
        assert_eq!(Route::of("/server/files/gcodes/a.gcode"), Route::Unknown);
    }

    #[test]
    fn a_folder_and_a_file_have_addresses_that_lead_back_to_them() {
        let folder = FilePath::parse("gcodes/50% ł #1").unwrap();
        let file = folder.join("a b?.gcode").unwrap();

        assert_eq!(
            Route::of(&Route::path_to_folder(&folder)),
            Route::Folder(folder)
        );
        assert_eq!(
            Route::of(&Route::path_to_file(&file)),
            Route::File(file.clone())
        );
        assert_eq!(
            Route::of("/files/config"),
            Route::Folder(FilePath::parse("config").unwrap())
        );
        assert_eq!(Route::path_to_folder(&FilePath::default()), "/files");
        assert_eq!(Route::File(file).page(), Some(Page::Files));
        assert_eq!(Route::of("/files/gcodes/%2e%2e/a"), Route::Unknown);
    }
}
