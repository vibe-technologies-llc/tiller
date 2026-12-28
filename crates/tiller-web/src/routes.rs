use leptos::{ev, prelude::*};
use tiller_client::{FilePath, Page, Subject};
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::{Element, MouseEvent};

const HOME: &str = "/";
const PRINTERS: &str = "dashboard/printers";
const SETUP: &str = "setup";
const EDIT: &str = "edit";
const MACROS: &str = "macros";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    Page(Page),
    Printers,
    Print(String),
    Folder(FilePath),
    File(FilePath),
    View(FilePath),
    Edit(Subject),
    Setup,
    Camera(String),
    #[cfg(debug_assertions)]
    Parts,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Departure {
    pub path: String,
    pub is_a_way_back: bool,
}

#[derive(Clone, Copy)]
pub struct Router {
    route: RwSignal<Route>,
    address: StoredValue<String>,
    guard: StoredValue<Option<Callback<Departure, bool>>>,
}

impl Route {
    pub fn of(path: &str) -> Self {
        let slug = path.trim_matches('/');

        #[cfg(debug_assertions)]
        if slug == "parts" {
            return Self::Parts;
        }

        if slug == PRINTERS {
            return Self::Printers;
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

        if let Some((EDIT, address)) = slug.split_once('/') {
            return FilePath::from_an_address(address)
                .as_ref()
                .and_then(subject_at)
                .map_or(Self::Unknown, Self::Edit);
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

    pub fn path_to_the_printers() -> String {
        format!("/{PRINTERS}")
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

    pub fn path_to_edit(subject: &Subject) -> Option<String> {
        let place = match subject {
            Subject::Gcode(path) | Subject::Configuration(path) => path.clone(),
            Subject::Macro { name } => FilePath::parse(MACROS)?.join(name)?,
        };

        Some(format!("/{EDIT}/{}", place.as_an_address()))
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
            Self::Edit(Subject::Macro { .. }) => Some(Page::Dashboard),
            Self::Edit(_) => Some(Page::Files),
            Self::Setup => Some(Page::Machine),
            Self::Camera(_) => Some(Page::Cameras),
            #[cfg(debug_assertions)]
            Self::Parts => None,
            Self::Printers | Self::Unknown => None,
        }
    }
}

impl Router {
    pub fn start() -> Self {
        let router = Self {
            route: RwSignal::new(here()),
            address: StoredValue::new(address()),
            guard: StoredValue::new(None),
        };

        let clicks = window_event_listener(ev::click, move |event| {
            if let Some(path) = path_to_follow(&event) {
                event.prevent_default();
                router.go(&path);
            }
        });
        let moves = window_event_listener(ev::popstate, move |_| router.was_moved_by_the_browser());

        on_cleanup(move || {
            clicks.remove();
            moves.remove();
        });

        router
    }

    #[cfg(test)]
    pub fn that_stays_at_home() -> Self {
        Self {
            route: RwSignal::new(Route::of(HOME)),
            address: StoredValue::new(HOME.to_owned()),
            guard: StoredValue::new(None),
        }
    }

    pub fn is_guarded_by(self, guard: Callback<Departure, bool>) {
        self.guard.set_value(Some(guard));
    }

    fn may_go(self, path: &str, is_a_way_back: bool) -> bool {
        if self.route.with_untracked(|route| *route == Route::of(path)) {
            return true;
        }

        self.guard.get_value().is_none_or(|guard| {
            guard.run(Departure {
                path: path.to_owned(),
                is_a_way_back,
            })
        })
    }

    fn was_moved_by_the_browser(self) {
        let path = address();

        if self.may_go(&path, true) {
            self.is_now_at(&path);
        } else {
            self.address.with_value(|stays| add_to_the_history(stays));
        }
    }

    fn is_now_at(self, path: &str) {
        self.address.set_value(path.to_owned());
        self.route.set(Route::of(path));
    }

    pub fn leave_for(self, departure: &Departure) {
        if departure.is_a_way_back {
            if let Ok(history) = window().history() {
                let _the_browser_tells_when_it_is_there = history.back();
            }
        } else {
            self.go(&departure.path);
        }
    }

    pub fn route(self) -> Route {
        self.route.get()
    }

    pub fn route_untracked(self) -> Route {
        self.route.get_untracked()
    }

    pub fn is_at(self, page: Page) -> bool {
        self.route.with(Route::page) == Some(page)
    }

    pub fn go(self, path: &str) {
        if !self.may_go(path, false) {
            return;
        }

        if address() != path {
            add_to_the_history(path);
        }

        self.is_now_at(path);
    }

    pub fn is_now_called(self, path: &str) {
        let route = Route::of(path);

        if self.route.with_untracked(|current| *current == route) {
            return;
        }

        if let Ok(history) = window().history() {
            let _the_page_stays_either_way =
                history.replace_state_with_url(&JsValue::NULL, "", Some(path));
        }

        self.address.set_value(path.to_owned());
        self.route.update_untracked(|current| *current = route);
    }

    pub fn go_instead(self, path: &str) {
        if let Ok(history) = window().history() {
            let _the_page_changes_either_way =
                history.replace_state_with_url(&JsValue::NULL, "", Some(path));
        }

        self.is_now_at(path);
    }
}

fn subject_at(place: &FilePath) -> Option<Subject> {
    if place.root() == MACROS {
        let name = place.in_its_root();

        (!name.is_empty() && !name.contains('/')).then(|| Subject::Macro {
            name: name.to_owned(),
        })
    } else {
        Subject::of_a_file(place)
    }
}

fn add_to_the_history(path: &str) {
    if let Ok(history) = window().history() {
        let _the_page_changes_either_way =
            history.push_state_with_url(&JsValue::NULL, "", Some(path));
    }
}

fn address() -> String {
    location().pathname().unwrap_or_default()
}

fn here() -> Route {
    Route::of(&address())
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
        assert_eq!(Route::of("/dashboard/printers"), Route::Printers);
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
    fn a_file_and_a_macro_that_are_edited_have_addresses_of_their_own() {
        let file = Subject::Gcode(FilePath::of_a_gcode("50% ł/a b?.gcode").unwrap());
        let park = Subject::Macro {
            name: "_PARK".to_owned(),
        };
        let configuration = Subject::Configuration(FilePath::parse("config/printer.cfg").unwrap());

        let to_the_file = Route::path_to_edit(&file).unwrap();
        let to_the_macro = Route::path_to_edit(&park).unwrap();

        assert_eq!(to_the_macro, "/edit/macros/_PARK");
        assert_eq!(Route::of(&to_the_file), Route::Edit(file.clone()));
        assert_eq!(Route::of(&to_the_macro), Route::Edit(park.clone()));
        assert_eq!(Route::Edit(file).page(), Some(Page::Files));
        assert_eq!(Route::Edit(park).page(), Some(Page::Dashboard));

        let address = Route::path_to_edit(&configuration).unwrap();

        assert_eq!(address, "/edit/config/printer.cfg");
        assert_eq!(Route::of(&address), Route::Edit(configuration));
        assert_eq!(Route::of("/edit/config/drawing.png"), Route::Unknown);
        assert_eq!(Route::of("/edit/macros"), Route::Unknown);
        assert_eq!(Route::of("/edit"), Route::Unknown);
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
