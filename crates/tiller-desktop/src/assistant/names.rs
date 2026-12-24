use std::collections::HashMap;

use tiller_link::Address;

use crate::preferences::SavedPrinter;

#[derive(Default)]
pub struct Names {
    numbered: HashMap<String, Vec<Address>>,
}

impl Names {
    pub fn learn(&mut self, visible: &[SavedPrinter]) {
        for printer in visible.iter().filter(|printer| is_shared(printer, visible)) {
            let namesakes = self.numbered.entry(plain(&printer.name)).or_default();

            if !namesakes.contains(&printer.address.0) {
                namesakes.push(printer.address.0.clone());
            }
        }
    }

    pub fn called(&self, printer: &SavedPrinter, visible: &[SavedPrinter]) -> String {
        let name = printer.name.trim();
        let number = self
            .numbered
            .get(&plain(name))
            .filter(|_| is_shared(printer, visible))
            .and_then(|known| {
                known
                    .iter()
                    .position(|address| *address == printer.address.0)
            });

        match number {
            Some(index) => format!("{name} ({})", index + 1),
            None => name.to_owned(),
        }
    }

    pub fn find<'a>(
        &self,
        wanted: &str,
        visible: &'a [SavedPrinter],
    ) -> Result<&'a SavedPrinter, NotFound> {
        let is_wanted = |name: &str| plain(name) == plain(wanted);
        let called: Vec<_> = visible
            .iter()
            .filter(|printer| is_wanted(&self.called(printer, visible)))
            .collect();

        match called[..] {
            [only] => Ok(only),
            [] if visible.iter().any(|printer| is_wanted(&printer.name)) => Err(NotFound::Several),
            [] => Err(NotFound::Unknown),
            _ => Err(NotFound::Several),
        }
    }

    pub fn all(&self, visible: &[SavedPrinter]) -> String {
        let names: Vec<_> = visible
            .iter()
            .map(|printer| self.called(printer, visible))
            .collect();

        names.join(", ")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotFound {
    Unknown,
    Several,
}

fn plain(name: &str) -> String {
    name.trim().to_lowercase()
}

fn is_shared(printer: &SavedPrinter, among: &[SavedPrinter]) -> bool {
    among
        .iter()
        .filter(|other| plain(&other.name) == plain(&printer.name))
        .count()
        > 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn printer(name: &str, address: &str) -> SavedPrinter {
        SavedPrinter::new(name.to_owned(), address.parse().unwrap())
    }

    #[test]
    fn namesakes_get_numbers_that_no_other_ever_gets() {
        let mut names = Names::default();
        let all = [
            printer("Ender", "10.0.0.1"),
            printer("Voron", "10.0.0.2"),
            printer("ender ", "10.0.0.3"),
            printer("Ender", "10.0.0.4"),
        ];

        names.learn(&all);

        assert_eq!(
            names.all(&all),
            "Ender (1), Voron, ender (2), Ender (3)".to_owned()
        );
        assert_eq!(names.find("ENDER (2)", &all), Ok(&all[2]));
        assert_eq!(names.find("Ender", &all), Err(NotFound::Several));

        let without_the_first = &all[1..];

        names.learn(without_the_first);

        assert_eq!(
            names.find("Ender (1)", without_the_first),
            Err(NotFound::Unknown)
        );
        assert_eq!(names.find("Ender (3)", without_the_first), Ok(&all[3]));
    }

    #[test]
    fn a_name_nobody_shares_is_left_as_it_is() {
        let mut names = Names::default();
        let all = [printer("Ender", "10.0.0.1"), printer("Voron", "10.0.0.2")];

        names.learn(&all);

        assert_eq!(names.find(" voron", &all), Ok(&all[1]));
        assert_eq!(names.find("Prusa", &all), Err(NotFound::Unknown));
    }

    #[test]
    fn a_name_that_looks_like_a_number_we_gave_means_nobody() {
        let mut names = Names::default();
        let all = [
            printer("Ender", "10.0.0.1"),
            printer("Ender", "10.0.0.2"),
            printer("Ender (2)", "10.0.0.3"),
        ];

        names.learn(&all);

        assert_eq!(names.find("Ender (2)", &all), Err(NotFound::Several));
    }
}
