use std::{fs::File, io, path::Path};

use rustix::ioctl::{Opcode, opcode};
use tiller_protocol::calls::cameras::{ControlChoice, ControlKind, DeviceControl};

use super::{GROUP, Question, opened, text};

const MOST_CONTROLS: usize = 128;
const LONGEST_MENU: i32 = 64;

const NUMBER: u32 = 1;
const SWITCH: u32 = 2;
const MENU: u32 = 3;
const MENU_OF_NUMBERS: u32 = 9;

const IS_DISABLED: u32 = 1;
const IS_READ_ONLY: u32 = 1 << 2;
const IS_INACTIVE: u32 = 1 << 4;
const IS_WRITE_ONLY: u32 = 1 << 6;
const THE_NEXT_ONE: u32 = 1 << 31;

#[repr(C)]
#[derive(Default)]
pub(super) struct Control {
    id: u32,
    kind: u32,
    name: [u8; 32],
    lowest: i32,
    highest: i32,
    step: i32,
    default: i32,
    flags: u32,
    reserved: [u32; 2],
}

#[repr(C)]
#[derive(Default)]
pub(super) struct MenuEntry {
    id: u32,
    index: i32,
    name: [u8; 32],
    reserved: u32,
}

#[repr(C)]
#[derive(Default)]
pub(super) struct Reading {
    id: u32,
    value: i32,
}

#[repr(C)]
pub(super) struct Setting {
    id: u32,
    value: i32,
}

pub(super) const NEXT_CONTROL: Opcode = opcode::read_write::<Control>(GROUP, 36);
pub(super) const NEXT_CHOICE: Opcode = opcode::read_write::<MenuEntry>(GROUP, 37);
pub(super) const READ_CONTROL: Opcode = opcode::read_write::<Reading>(GROUP, 27);
pub(super) const SET_CONTROL: Opcode = opcode::read_write::<Setting>(GROUP, 28);

pub fn controls(device: &Path) -> io::Result<Vec<DeviceControl>> {
    let device = opened(device)?;

    Ok(offered(&device)
        .into_iter()
        .filter_map(|control| described(&device, &control))
        .collect())
}

pub fn set_control(device: &Path, key: &str, value: i32) -> io::Result<()> {
    let device = opened(device)?;

    let control = offered(&device)
        .into_iter()
        .find(|control| key_of(&text(&control.name)) == key)
        .ok_or(io::ErrorKind::NotFound)?;

    Setting {
        id: control.id,
        value,
    }
    .ask(&device)
}

fn offered(device: &File) -> Vec<Control> {
    let mut last = 0;

    (0..MOST_CONTROLS)
        .map_while(|_| {
            let mut control = Control {
                id: last | THE_NEXT_ONE,
                ..Control::default()
            };

            control.ask(device).ok()?;

            let went_on = control.id > last;

            last = control.id;

            went_on.then_some(control)
        })
        .filter(|control| control.flags & (IS_DISABLED | IS_READ_ONLY | IS_WRITE_ONLY) == 0)
        .collect()
}

fn described(device: &File, control: &Control) -> Option<DeviceControl> {
    let kind = match control.kind {
        NUMBER => ControlKind::Number,
        SWITCH => ControlKind::Switch,
        MENU | MENU_OF_NUMBERS => ControlKind::Choice,
        _ => return None,
    };
    let choices = match kind {
        ControlKind::Choice => choices(device, control),
        ControlKind::Number | ControlKind::Switch => Vec::new(),
    };

    let mut reading = Reading {
        id: control.id,
        ..Reading::default()
    };
    let name = text(&control.name);

    reading.ask(device).ok()?;

    Some(DeviceControl {
        key: key_of(&name),
        name,
        kind,
        lowest: control.lowest,
        highest: control.highest,
        step: control.step.max(1),
        default: control.default,
        value: reading.value,
        choices,
        is_inactive: control.flags & IS_INACTIVE != 0,
    })
}

fn choices(device: &File, control: &Control) -> Vec<ControlChoice> {
    let last = control
        .highest
        .min(control.lowest.saturating_add(LONGEST_MENU));

    (control.lowest..=last)
        .filter_map(|index| {
            let mut entry = MenuEntry {
                id: control.id,
                index,
                ..MenuEntry::default()
            };

            entry.ask(device).ok()?;

            let name = if control.kind == MENU_OF_NUMBERS {
                number_in(entry.name).to_string()
            } else {
                text(&entry.name)
            };

            Some(ControlChoice { value: index, name })
        })
        .collect()
}

fn number_in(name: [u8; 32]) -> i64 {
    i64::from_ne_bytes(*name.first_chunk().unwrap_or(&[0; 8]))
}

pub(super) fn key_of(name: &str) -> String {
    name.split(|sign: char| !sign.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .join("_")
}
