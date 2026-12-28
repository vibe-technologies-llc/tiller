use std::collections::HashMap;

use tiller_client::{
    ConsoleFilters, Depth, FilePath, FileSearch, Films, Logs, Onlooker, Reach, SpoolPicker,
};
use tiller_link::Link;

use crate::PrinterArea;

#[derive(Clone, Debug)]
pub struct FolderWish {
    pub folder: FilePath,
    pub search: FileSearch,
}

#[derive(Clone, Debug, Default)]
pub struct Wishes {
    pub files: Option<FolderWish>,
    pub history: Option<usize>,
    pub statistics: Option<Reach>,
    pub print: Option<String>,
    pub cameras: Option<Onlooker>,
    pub camera_setup: Option<String>,
    pub films: Option<usize>,
    pub lights: bool,
    pub spool_picker: Option<SpoolPicker>,
    pub console_filters: ConsoleFilters,
    asked: HashMap<PrinterArea, u64>,
}

impl Wishes {
    pub fn ask_for(&mut self, area: PrinterArea) {
        *self.asked.entry(area).or_default() += 1;
    }

    pub fn times_asked_for(&self, area: PrinterArea) -> Option<u64> {
        self.asked.get(&area).copied()
    }

    pub fn read_again(&self, link: &Link) {
        if let Some(wish) = &self.files {
            link.read_files(&wish.folder, wish.search.depth());
        }

        if self.asked.contains_key(&PrinterArea::Queue) {
            link.read_queue();
        }

        if let Some(newest) = self.history {
            read_the_history(link, newest);
        }

        if let Some(reach) = self.statistics {
            read_the_statistics(link, reach);
        }

        if let Some(id) = &self.print {
            look_up_the_print(link, id);
        }

        if self.cameras.is_some() {
            link.read_cameras();
        }

        if let Some(uid) = &self.camera_setup {
            link.set_up_a_camera(uid);
        }

        if self.films.is_some() {
            read_the_timelapse(link);
        }

        if self.lights {
            link.read_lights();
        }

        if self.asked.contains_key(&PrinterArea::Machine) {
            read_the_machine(link);
        }

        if self.asked.contains_key(&PrinterArea::Spools) {
            link.read_spools();
        }

        if self.spool_picker.is_some() {
            link.open_the_spool_list();
        }

        if self.asked.contains_key(&PrinterArea::Receivers) {
            link.read_receivers();
        }

        if self.asked.contains_key(&PrinterArea::Settings) {
            read_the_settings(link);
        }
    }
}

pub fn read_the_settings(link: &Link) {
    link.read_settings();
    link.look_for_presets_elsewhere();
}

pub fn read_the_history(link: &Link, newest: usize) {
    link.read_prints(Reach::newest(newest));
    link.read_prices();
}

pub fn read_the_statistics(link: &Link, reach: Reach) {
    link.read_prints(reach);
    link.read_prices();
}

pub fn look_up_the_print(link: &Link, id: &str) {
    link.look_up_print(id);
    link.read_prices();
}

pub fn read_the_timelapse(link: &Link) {
    link.read_timelapse();
    link.look_into_folder(&Films::folder(), Depth::Here);
}

pub fn read_the_machine(link: &Link) {
    link.read_computer();
    link.read_updates();

    if let Some(folder) = Logs::folder() {
        link.look_into_folder(&folder, Depth::Here);
    }
}
