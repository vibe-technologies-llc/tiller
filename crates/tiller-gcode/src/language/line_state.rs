use super::{
    configuration::Configuration,
    marks::{self, Mark},
    syntax,
    templates::{self, Open},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Inside {
    File,
    Picture,
    Configuration(Configuration),
    Macro,
    Template(Open),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineState(pub(super) Inside);

impl LineState {
    pub const FILE: Self = Self(Inside::File);
    pub const MACRO: Self = Self(Inside::Macro);

    pub fn configuration() -> Self {
        Self(Inside::Configuration(Configuration::default()))
    }

    pub fn gcode_in(self, line: &str) -> Option<(usize, Self)> {
        let Inside::Configuration(config) = self.0 else {
            return None;
        };

        let read = config.read(line);

        (read.after.state.kind() == super::ValueKind::Gcode && !read.value.is_empty())
            .then(|| (read.value.start, Self::with_template(read.open)))
    }

    #[must_use]
    pub fn after(self, line: &[u8]) -> Self {
        match self.0 {
            Inside::Configuration(config) => str::from_utf8(line).map_or(self, |line| {
                Self(Inside::Configuration(config.read(line).after))
            }),

            Inside::File | Inside::Picture => self.after_a_line_of_a_file(line),

            Inside::Macro | Inside::Template(_) => {
                let written = &line[..syntax::end_of_configuration(line)];

                Self::with_template(templates::scan(written, self.open_template()).open)
            }
        }
    }

    pub fn is_settled_by(line_of_a_file: &[u8]) -> bool {
        !line_of_a_file.trim_ascii_start().starts_with(b";")
    }

    pub(super) fn is_in_a_macro(self) -> bool {
        matches!(self.0, Inside::Macro | Inside::Template(_))
    }

    pub(super) fn open_template(self) -> Option<Open> {
        match self.0 {
            Inside::Template(open) => Some(open),
            _ => None,
        }
    }

    pub(super) fn with_template(open: Option<Open>) -> Self {
        open.map_or(Self::MACRO, |open| Self(Inside::Template(open)))
    }

    pub(super) fn is_in_a_picture(self) -> bool {
        self.0 == Inside::Picture
    }

    fn after_a_line_of_a_file(self, line: &[u8]) -> Self {
        if Self::is_settled_by(line) {
            return Self::FILE;
        }

        let text = line.trim_ascii();

        match marks::read(text) {
            Some(Mark::PictureBegins { .. }) => Self(Inside::Picture),
            None if self.is_in_a_picture() && marks::is_picture_data(text) => self,
            _ => Self::FILE,
        }
    }
}
