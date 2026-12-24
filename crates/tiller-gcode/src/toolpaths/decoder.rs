use std::{mem, ops::Range};

use super::{
    LineKind, PathLayer, Toolpaths, arcs,
    line_end::LineEnd,
    piece::{Look, Pen, Stand, in_microns, in_millimetres},
    thinning::GRAINS,
};
use crate::{
    Bounds,
    lines::LONGEST_LINE,
    motion::{Command, Motion, Moved},
    moves::begins_a_layer,
};

const LONGEST_PIECE: usize = 32 * 1024;
const ANOTHER_HEIGHT: f64 = 0.04;
const NO_TOOL: u32 = 255;
const THINNED_FOR_EACH_BYTE: usize = 8;
const NAMES_AN_EXTRUDER: &[u8] = b"ACTIVATE_EXTRUDER";
const EXTRUDER: &str = "extruder";

#[derive(Debug)]
pub struct ToolpathDecoder {
    paths: Toolpaths,
    motion: Motion,
    pen: Pen,
    look: Look,
    open: Option<PathLayer>,
    has_printed: bool,
    has_marks: bool,
    next_is_due: bool,
    height: Option<f64>,
    line_end: LineEnd,
    read: u64,
    line_begins_at: u64,
    most: usize,
    grain: Option<usize>,
    to_thin: Range<usize>,
}

impl ToolpathDecoder {
    pub fn holding_at_most(most: usize) -> Self {
        Self {
            paths: Toolpaths::default(),
            motion: Motion::default(),
            pen: Pen::default(),
            look: Look::default(),
            open: None,
            has_printed: false,
            has_marks: false,
            next_is_due: false,
            height: None,
            line_end: LineEnd::default(),
            read: 0,
            line_begins_at: 0,
            most,
            grain: None,
            to_thin: 0..0,
        }
    }

    pub fn bytes_read(&self) -> u64 {
        self.read
    }

    pub fn bytes_held(&self) -> usize {
        self.paths.held + self.pen.length()
    }

    pub fn is_full(&self) -> bool {
        self.paths.simplified.ends_early
    }

    pub fn read(&mut self, piece: &[u8]) {
        for part in piece.split_inclusive(|byte| *byte == b'\n') {
            self.read += part.len() as u64;

            match part.strip_suffix(b"\n") {
                Some(line) => self.end_a_line(line),
                None => self.line_end.keep(part),
            }
        }
    }

    pub fn finish(mut self) -> Toolpaths {
        if let Some(line) = self.line_end.take() {
            self.line(&line);
        }

        self.close_the_layer();
        self.paths
    }

    fn end_a_line(&mut self, rest: &[u8]) {
        if self.line_end.is_empty() {
            self.line(rest);
        } else {
            self.line_end.keep(rest);

            if let Some(line) = self.line_end.take() {
                self.line(&line);
                self.line_end.give_back(line);
            }
        }

        self.line_begins_at = self.read;
    }

    fn line(&mut self, line: &[u8]) {
        if self.is_full() || line.len() > LONGEST_LINE {
            return;
        }

        let line = line.trim_ascii();

        match line.first() {
            Some(b';') => self.comment(line),
            Some(_) => self.code(line),
            None => {}
        }
    }

    fn comment(&mut self, comment: &[u8]) {
        let Ok(comment) = str::from_utf8(comment) else {
            return;
        };
        let comment = comment.trim_start_matches(';').trim_start();

        if let Some(kind) = LineKind::named_in(comment) {
            self.look.kind = kind;
        } else if begins_a_layer(comment) {
            self.meet_a_mark();
        }
    }

    fn meet_a_mark(&mut self) {
        if !mem::replace(&mut self.has_marks, true) {
            self.begin_with_what_was_before();
        } else if self.has_printed {
            self.next_is_due = true;
        }
    }

    fn begin_with_what_was_before(&mut self) {
        let Some(first) = self.paths.layers.first().or(self.open.as_ref()).copied() else {
            return;
        };

        self.lift_a_piece();
        self.paths.held -= self.paths.layers.len() * size_of::<PathLayer>();

        let steps = self
            .paths
            .layers
            .drain(..)
            .chain(self.open.take())
            .map(|layer| layer.steps)
            .sum();

        self.open = Some(PathLayer {
            steps,
            pieces: self.paths.pieces.len(),
            ..first
        });
        self.has_printed = false;
        self.height = None;
        self.paths.bounds = None;
    }

    fn code(&mut self, line: &[u8]) {
        let Some(command) = Command::parse(line) else {
            self.follow_the_extruder(line);
            return;
        };

        if command.letter == b'T' {
            if command.number < NO_TOOL
                && let Ok(tool) = u8::try_from(command.number)
            {
                self.look.tool = tool;
            }

            return;
        }

        if command.letter == b'G' && command.number <= 3 {
            self.keep_the_speed(&command);
        }

        if let Some(moved) = self.motion.follow(&command) {
            self.go(&moved);
        }
    }

    fn follow_the_extruder(&mut self, line: &[u8]) {
        let is_told = line
            .get(..NAMES_AN_EXTRUDER.len())
            .is_some_and(|name| name.eq_ignore_ascii_case(NAMES_AN_EXTRUDER));

        if !is_told {
            return;
        }

        let number = str::from_utf8(line)
            .ok()
            .and_then(|line| line.split_once('='))
            .and_then(|(_, name)| name.trim().strip_prefix(EXTRUDER))
            .and_then(|number| match number {
                "" => Some(0),
                number => number.parse().ok(),
            });

        self.look.tool = number.unwrap_or(self.look.tool);
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn keep_the_speed(&mut self, command: &Command) {
        if let Some(speed) = command.value(b'F').filter(|speed| *speed > 0.0) {
            self.look.millimetres_a_minute = speed.round().max(1.0) as u32;
        }
    }

    fn go(&mut self, moved: &Moved) {
        let is_printing = moved.extrudes() && moved.is_over_the_bed();
        let known = |place: [Option<f64>; 3]| Some([place[0]?, place[1]?, place[2].unwrap_or(0.0)]);

        let Some(to) = known(moved.to) else {
            return;
        };

        let Some(from) = known(moved.from) else {
            self.jump_to(to);
            return;
        };

        if self.begins_another_layer(is_printing, to[2]) {
            self.close_the_layer();
        }

        let before = self.line_begins_at;

        if self.open.is_none() {
            self.has_printed = false;
            self.next_is_due = false;
            self.height = None;
            self.open = Some(PathLayer {
                height: to[2],
                begins_at: before,
                ends_at: before,
                steps: 0,
                first_piece: self.paths.pieces.len(),
                pieces: 0,
            });
        }

        self.jump_to(from);

        if self.pen.is_empty() {
            self.pen.go_to(Stand {
                offset: before,
                ..self.pen.stand()
            });
        }

        match moved.arc {
            Some(arc) => {
                for corner in arcs::along(arc, from, to) {
                    self.step(corner, is_printing);
                }
            }

            None => self.step(to, is_printing),
        }

        if let Some(layer) = &mut self.open {
            layer.ends_at = self.read;

            if is_printing && !self.has_printed {
                layer.height = to[2];
            }
        }

        if is_printing {
            self.has_printed = true;
            self.height.get_or_insert(to[2]);
        }
    }

    fn jump_to(&mut self, place: [f64; 3]) {
        let at = place.map(in_microns);

        if at != self.pen.stand().at {
            self.lift_a_piece();
            self.pen.go_to(Stand {
                at,
                ..self.pen.stand()
            });
        }
    }

    fn begins_another_layer(&self, is_printing: bool, height: f64) -> bool {
        if self.has_marks {
            return self.next_is_due;
        }

        is_printing
            && self
                .height
                .is_some_and(|below| (height - below).abs() > ANOTHER_HEIGHT)
    }

    fn step(&mut self, to: [f64; 3], is_printing: bool) {
        let from = self.pen.stand().at;
        let at = to.map(in_microns);

        if at == from {
            return;
        }

        if is_printing {
            self.count(in_millimetres(from), to);
        }

        self.pen.step(
            Stand {
                at,
                offset: self.read,
                look: self.look,
            },
            is_printing,
        );

        if let Some(layer) = &mut self.open {
            layer.steps += 1;
        }

        if self.pen.length() >= LONGEST_PIECE {
            self.lift_a_piece();
        }
    }

    fn count(&mut self, from: [f64; 3], to: [f64; 3]) {
        let length = (to[0] - from[0]).hypot(to[1] - from[1]);

        self.paths.tally.count(self.look, length);

        if self.look.kind != LineKind::OwnGcode {
            for [x, y, _] in [from, to] {
                let bounds = self.paths.bounds.unwrap_or(Bounds::of_one([x, y]));

                self.paths.bounds = Some(bounds.stretched_to([x, y]));
            }
        }
    }

    fn close_the_layer(&mut self) {
        self.lift_a_piece();

        if let Some(layer) = self.open.take().filter(|layer| layer.steps > 0) {
            self.paths.held += size_of::<PathLayer>();
            self.paths.layers.push(layer);
        }
    }

    fn lift_a_piece(&mut self) {
        if self.pen.is_empty() {
            return;
        }

        let mut piece = self.pen.lift();

        if let Some(grain) = self.grain {
            piece = GRAINS[grain].thin(&piece);
        }

        let taken = piece.bytes();

        self.paths.held += taken;
        self.paths.pieces.push(piece);

        if let Some(layer) = &mut self.open {
            layer.pieces += 1;
        }

        self.make_room(taken);
    }

    fn make_room(&mut self, taken: usize) {
        let mut left = taken * THINNED_FOR_EACH_BYTE;

        while left > 0 {
            if self.to_thin.is_empty() && self.paths.held > self.most / 9 * 8 {
                self.take_a_coarser_grain();
            }

            let Some((index, grain)) = self.to_thin.next().zip(self.grain) else {
                return;
            };
            let piece = &mut self.paths.pieces[index];
            let before = piece.bytes();

            *piece = GRAINS[grain].thin(piece);
            self.paths.held = self.paths.held - before + piece.bytes();
            left = left.saturating_sub(before);
        }
    }

    fn take_a_coarser_grain(&mut self) {
        let next = self.grain.map_or(0, |grain| grain + 1);

        if let Some(grain) = GRAINS.get(next) {
            self.grain = Some(next);
            self.to_thin = 0..self.paths.pieces.len();
            self.paths.simplified = grain.simplified();
        } else if self.paths.held > self.most {
            self.paths.simplified.ends_early = true;
        }
    }
}
