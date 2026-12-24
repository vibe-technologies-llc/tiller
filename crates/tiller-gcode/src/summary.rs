use std::io::{Read, Seek};

use crate::{
    GcodeError, Metadata, PrintObject, Thumbnail,
    first_layer::Measured,
    later_parts,
    lines::Lines,
    motion::Command,
    moves::Moves,
    scan::Scan,
    slicer::{self, Slicer},
};

const TAIL: u64 = 1024 * 1024;
const MOST_WINDOWS_BACK: u64 = 8;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GcodeSummary {
    pub metadata: Metadata,
    pub objects: Vec<PrintObject>,
    pub thumbnails: Vec<Thumbnail>,
}

pub fn read_metadata(gcode: impl Read + Seek) -> Result<GcodeSummary, GcodeError> {
    let mut lines = Lines::open(gcode)?;
    let mut scan = Scan::default();
    let mut skipped_from = None;
    let tail = lines.size().saturating_sub(TAIL);

    while let Some(line) = lines.next()? {
        scan.read(&line, line.offset >= tail);

        if lines.position() < tail && scan.has_read_enough() {
            skipped_from = Some(lines.position());
            scan.skip();
            lines.seek_to_line_after(tail)?;
        }
    }

    if let Some(label) = scan.first_label_of_parts_one_after_another() {
        later_parts::draw_their_first_layers(
            &mut lines,
            label,
            &scan.objects.found,
            &mut scan.moves.first_layer,
        )?;
    }

    let measured = first_layer_bounds(&scan);
    let mut metadata = slicer::read(scan.slicer, &scan.notes, &scan.moves);

    if let Some(from) = skipped_from.filter(|_| metadata.object_height.is_none()) {
        metadata.object_height = height_before(&mut lines, from, tail, &scan.moves)?;
    }

    metadata.file_processors = scan.processors;
    metadata.gcode_start_byte = scan.first_command;
    metadata.gcode_end_byte = scan.last_command_end;
    metadata.first_layer_bounds = measured.map(|measured| measured.whole);
    metadata.first_layer_bounds_without_tower =
        measured.and_then(|measured| measured.without_the_tower);
    metadata.drop_what_is_too_long();

    Ok(GcodeSummary {
        metadata,
        objects: scan.objects.found,
        thumbnails: scan.thumbnails.found,
    })
}

fn first_layer_bounds(scan: &Scan) -> Option<Measured> {
    let first_layer = &scan.moves.first_layer;
    let is_cura = scan.slicer.as_ref().is_some_and(Slicer::is_cura);

    let is_the_skirt_a_brim = scan.notes.is_a_brim_written_as_a_skirt()
        || (is_cura
            && !scan.notes.cura_adhesion_is_chosen()
            && first_layer.skirt_might_be_a_brim());

    if let Some(outlines) = scan.objects.bounds() {
        return first_layer.bounds_beside(outlines, is_the_skirt_a_brim);
    }

    (!scan.notes.prints_one_object_at_a_time())
        .then(|| first_layer.bounds(is_the_skirt_a_brim))
        .flatten()
}

fn height_before<R: Read + Seek>(
    lines: &mut Lines<R>,
    from: u64,
    tail: u64,
    moves: &Moves,
) -> Result<Option<f64>, GcodeError> {
    let mut end = tail;

    for _ in 0..MOST_WINDOWS_BACK {
        if end <= from {
            break;
        }

        let start = end.saturating_sub(TAIL).max(from);
        let mut window = moves.after_a_skip();

        lines.seek_to_line_after(start)?;

        while lines.position() < end
            && let Some(line) = lines.next()?
        {
            if !line.begins || !line.ends {
                continue;
            }

            if let Some(comment) = line.text.strip_prefix(b";") {
                window.read_comment(String::from_utf8_lossy(comment).trim());
            } else if let Some(command) = Command::parse(line.text) {
                window.read_command(&command);
            }
        }

        if let Some(height) = window.highest() {
            return Ok(Some(height));
        }

        end = start;
    }

    Ok(None)
}
