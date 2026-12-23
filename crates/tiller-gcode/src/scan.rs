use crate::{
    later_parts::FirstLabel,
    lines::Line,
    motion::Command,
    moves::Moves,
    notes::Notes,
    object::{Boundary, Objects},
    slicer::Slicer,
    thumbnail::Thumbnails,
};

const HEAD: u64 = 1024 * 1024;
const MOST_AROUND_A_THUMBNAIL: u64 = 1024 * 1024;
const MOST_FOR_THE_FIRST_LAYER: u64 = 16 * 1024 * 1024;

const PROCESSORS: [(&str, &str); 2] = [
    (
        "Pre-Processed for Cancel-Object support by preprocess_cancellation ",
        "preprocess_cancellation",
    ),
    ("Processed by klipper_estimator ", "klipper_estimator"),
];

#[derive(Debug, Default)]
pub struct Scan {
    counted: u64,
    pub first_command: Option<u64>,
    pub last_command_end: Option<u64>,
    first_label: Option<FirstLabel>,
    pub slicer: Option<Slicer>,
    pub processors: Vec<String>,
    pub notes: Notes,
    pub moves: Moves,
    pub objects: Objects,
    pub thumbnails: Thumbnails,
}

impl Scan {
    pub fn read(&mut self, line: &Line, is_in_the_tail: bool) {
        let is_at_an_end = is_in_the_tail || self.is_in_the_head();
        let text = line.text.trim_ascii_start();
        let mut in_thumbnails = 0;

        if line.begins && text.starts_with(b";") {
            in_thumbnails = self.read_comment(text, is_at_an_end);
        } else {
            self.thumbnails.abandon();

            if line.begins && !text.is_empty() {
                self.read_code(line, text, is_at_an_end);
            }
        }

        self.counted += line.length.saturating_sub(in_thumbnails);
    }

    fn read_comment(&mut self, text: &[u8], is_at_an_end: bool) -> u64 {
        let text = String::from_utf8_lossy(text);
        let comment = text.trim_start_matches(';').trim();

        if is_at_an_end {
            let in_thumbnails = self.thumbnails.read(comment);

            if in_thumbnails > 0 || self.thumbnails.is_inside() {
                return in_thumbnails as u64;
            }

            self.read_note(comment);
        }

        self.moves.read_comment(comment);

        0
    }

    fn read_note(&mut self, comment: &str) {
        self.notes.read(comment);

        if self.slicer.is_none() {
            self.slicer = Slicer::identify(comment);
        }

        for (signature, name) in PROCESSORS {
            if comment.starts_with(signature) && !self.processors.iter().any(|seen| seen == name) {
                self.processors.push(name.to_owned());
            }
        }
    }

    fn read_code(&mut self, line: &Line, text: &[u8], is_at_an_end: bool) {
        let Some(command) = Command::parse(text) else {
            if let Some(boundary) = Boundary::parse(text) {
                self.first_label.get_or_insert_with(|| FirstLabel {
                    offset: line.offset,
                    moves_so_far: self.moves.after_a_skip(),
                });
                self.moves.read_boundary(boundary);
            } else if is_at_an_end && text[0].eq_ignore_ascii_case(&b'E') {
                self.objects.read(&String::from_utf8_lossy(text));
            }

            return;
        };

        if matches!(command.letter, b'G' | b'M') {
            self.first_command
                .get_or_insert(line.offset.saturating_sub(1));
            self.last_command_end = Some(line.offset + line.length);
        }

        if line.ends {
            self.moves.read_command(&command);
        }
    }

    pub fn first_label_of_parts_one_after_another(&mut self) -> Option<FirstLabel> {
        let has_later_parts = self.objects.found.len() > 1
            && self.objects.bounds().is_some()
            && self.notes.prints_one_object_at_a_time();

        self.first_label.take().filter(|_| has_later_parts)
    }

    pub fn skip(&mut self) {
        self.last_command_end = None;
        self.thumbnails.abandon();
        self.moves.skip();
    }

    pub fn has_read_enough(&self) -> bool {
        let has_the_first_layer = self.moves.first_layer.has_ended();
        let is_too_far = self.counted > HEAD + MOST_FOR_THE_FIRST_LAYER;

        !self.is_in_the_head() && (has_the_first_layer || is_too_far)
    }

    fn is_in_the_head(&self) -> bool {
        let is_finishing_a_thumbnail =
            self.thumbnails.is_inside() && self.counted < HEAD + MOST_AROUND_A_THUMBNAIL;

        self.counted < HEAD || is_finishing_a_thumbnail
    }
}
