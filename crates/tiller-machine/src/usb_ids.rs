use std::collections::HashMap;

use crate::tree::Tree;

const LISTS: [&str; 3] = [
    "usr/share/hwdata/usb.ids",
    "usr/share/misc/usb.ids",
    "var/lib/usbutils/usb.ids",
];

const KNOWN_WITHOUT_A_LIST: [(&str, &str); 3] = [
    ("1d50", "OpenMoko, Inc."),
    ("1d50:614e", "Klipper 3d-Printer Firmware"),
    ("1d50:6177", "Katapult Bootloader (CDC_ACM)"),
];

const SAYING_NOTHING: [&str; 6] = [
    "?",
    "none",
    "undefined",
    "reserved/undefined",
    "unused",
    "no subclass",
];

#[derive(Debug, Default)]
pub struct UsbIds {
    products: HashMap<String, String>,
    classes: HashMap<String, String>,
}

impl UsbIds {
    pub fn read(tree: &Tree) -> Self {
        let list = LISTS.iter().find_map(|path| tree.text(path));
        let mut ids = list.map_or_else(Self::default, |list| Self::parse(&list));

        for (id, name) in KNOWN_WITHOUT_A_LIST {
            ids.products
                .entry(id.to_owned())
                .or_insert_with(|| name.to_owned());
        }

        ids
    }

    fn parse(list: &str) -> Self {
        let mut ids = Self::default();
        let mut is_a_class = false;
        let mut above = Vec::<String>::new();

        for line in list.lines() {
            let depth = line.bytes().take_while(|byte| *byte == b'\t').count();
            let entry = &line[depth..];

            if entry.is_empty() || entry.starts_with('#') || depth > above.len() {
                continue;
            }

            let Some((id, name)) = entry.split_once(char::is_whitespace) else {
                continue;
            };

            let (id, name) = match (depth, id) {
                (0, "C") => {
                    is_a_class = true;

                    match name.trim().split_once(char::is_whitespace) {
                        Some(class) => class,
                        None => continue,
                    }
                }

                (0, vendor) if vendor.len() == 4 && is_hex(vendor) => {
                    is_a_class = false;
                    (id, name)
                }

                (0, _) => {
                    above.clear();
                    continue;
                }

                _ => (id, name),
            };

            above.truncate(depth);
            above.push(id.to_lowercase());

            let names = if is_a_class {
                &mut ids.classes
            } else {
                &mut ids.products
            };

            names.insert(above.join(":"), name.trim().to_owned());
        }

        ids
    }

    pub fn vendor(&self, vendor: &str) -> Option<&str> {
        self.products.get(vendor).map(String::as_str)
    }

    pub fn product(&self, vendor: &str, product: &str) -> Option<&str> {
        self.products
            .get(&format!("{vendor}:{product}"))
            .map(String::as_str)
    }

    pub fn class(&self, path: &[&str]) -> Option<String> {
        self.classes
            .get(&path.join(":"))
            .filter(|name| !SAYING_NOTHING.contains(&&*name.to_lowercase()))
            .cloned()
    }
}

fn is_hex(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "# list\n\
        1d6b  Linux Foundation\n\
        \t0002  2.0 root hub\n\
        \t\t00  an interface\n\
        AT 0100  USB Streaming\n\
        \t01  not a class\n\
        C 09  Hub\n\
        \t00  Unused\n\
        \t\t01  Single TT\n\
        HID 21  HID\n";

    #[test]
    fn products_and_classes_are_told_apart_from_the_rest_of_the_list() {
        let ids = UsbIds::parse(LIST);

        assert_eq!(ids.vendor("1d6b"), Some("Linux Foundation"));
        assert_eq!(ids.product("1d6b", "0002"), Some("2.0 root hub"));
        assert_eq!(ids.class(&["09"]).as_deref(), Some("Hub"));
        assert_eq!(ids.class(&["09", "00"]), None);
        assert_eq!(ids.class(&["09", "00", "01"]).as_deref(), Some("Single TT"));
        assert_eq!(ids.classes.len(), 3);
        assert_eq!(ids.products.len(), 3);
    }
}
