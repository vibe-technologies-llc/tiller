use super::units::Unit;

const PICTURE_BEGINS: [&str; 3] = [
    "thumbnail begin ",
    "thumbnail_QOI begin ",
    "thumbnail_JPG begin ",
];
const PICTURE_ENDS: [&str; 3] = ["thumbnail end", "thumbnail_QOI end", "thumbnail_JPG end"];
const FEATURE_PREFIXES: [&str; 3] = ["TYPE:", "FEATURE:", "feature "];
const SETTINGS_IN_PIECES: &str = "SETTING_3 ";
const INDENTED_SETTING: &[u8] = b";   ";
const LONGEST_FEATURE_NAME: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark<'a> {
    Feature(&'a str),
    Sign(&'static Sign, &'a str),
    PictureBegins { size: &'a str },
    PictureEnds,
    Setting { name: &'a str, value: &'a str },
    SettingsInPieces,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignKind {
    Layer,
    Object,
    Feature,
    Settings,
    Picture,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Sign {
    written: &'static str,
    pub kind: SignKind,
    pub title: &'static str,
    pub summary: &'static str,
    pub unit: Unit,
}

const fn sign(
    written: &'static str,
    kind: SignKind,
    title: &'static str,
    summary: &'static str,
) -> Sign {
    Sign {
        written,
        kind,
        title,
        summary,
        unit: Unit::Text,
    }
}

impl Sign {
    const fn in_unit(self, unit: Unit) -> Self {
        Self { unit, ..self }
    }

    fn read<'a>(&'static self, comment: &'a str) -> Option<Mark<'a>> {
        let rest = comment.strip_prefix(self.written)?;
        let takes_a_value = self.written.ends_with([':', ' ', '=']);

        (takes_a_value || rest.trim().is_empty()).then(|| Mark::Sign(self, rest.trim()))
    }
}

use SignKind::{Feature, Layer, Object, Picture, Settings};

static SIGNS: [Sign; 48] = [
    sign(
        "LAYER_CHANGE",
        Layer,
        "Next layer",
        "A new layer begins here",
    ),
    sign(
        "CHANGE_LAYER",
        Layer,
        "Next layer",
        "A new layer begins here",
    ),
    sign(
        "BEFORE_LAYER_CHANGE",
        Layer,
        "Before the next layer",
        "What the slicer was told to do before each layer follows",
    ),
    sign(
        "AFTER_LAYER_CHANGE",
        Layer,
        "After a new layer",
        "What the slicer was told to do after each new layer follows",
    ),
    sign(
        "LAYER_COUNT:",
        Layer,
        "Number of layers",
        "How many layers the print has",
    )
    .in_unit(Unit::Count),
    sign(
        "LAYER:",
        Layer,
        "Next layer",
        "The layer with this number begins, counted from 0",
    )
    .in_unit(Unit::Count),
    sign(
        "LAYER_HEIGHT:",
        Layer,
        "Layer height",
        "How thick this layer is",
    )
    .in_unit(Unit::Millimetres),
    sign(
        "Z:",
        Layer,
        "Height of the layer",
        "How far above the bed the top of this layer is",
    )
    .in_unit(Unit::Millimetres),
    sign(
        "Z_HEIGHT:",
        Layer,
        "Height of the layer",
        "How far above the bed the top of this layer is",
    )
    .in_unit(Unit::Millimetres),
    sign(
        "HEIGHT:",
        Layer,
        "Line height",
        "How thick the lines from here on are",
    )
    .in_unit(Unit::Millimetres),
    sign(
        "WIDTH:",
        Feature,
        "Line width",
        "How wide the lines from here on are",
    )
    .in_unit(Unit::Millimetres),
    sign(
        "LINE_WIDTH:",
        Feature,
        "Line width",
        "How wide the lines from here on are",
    )
    .in_unit(Unit::Millimetres),
    sign(
        "layer num/total_layer_count:",
        Layer,
        "Layer number",
        "Which layer this is, and of how many",
    ),
    sign(
        "--- layer ",
        Layer,
        "Next layer",
        "The layer with this number begins, counted from 0",
    ),
    sign(
        "<layer ",
        Layer,
        "Next layer",
        "The layer with this number begins, counted from 0",
    ),
    sign(
        "TIME_ELAPSED:",
        Layer,
        "Time so far",
        "How long the slicer thinks the print has taken up to here",
    )
    .in_unit(Unit::Seconds),
    sign(
        "REMAINING_TIME:",
        Layer,
        "Time left",
        "How long the slicer thinks the rest takes",
    )
    .in_unit(Unit::Seconds),
    sign(
        "PRINTING_TIME:",
        Layer,
        "Time so far",
        "How long the slicer thinks the print has taken up to here",
    )
    .in_unit(Unit::Seconds),
    sign(
        "MESH:NONMESH",
        Object,
        "No object",
        "What follows belongs to no object",
    ),
    sign(
        "MESH:",
        Object,
        "Object",
        "What follows belongs to this object",
    ),
    sign(
        "printing object ",
        Object,
        "Object",
        "What follows belongs to this object",
    ),
    sign(
        "stop printing object ",
        Object,
        "End of an object",
        "This object is done for this layer",
    ),
    sign(
        "start object id:",
        Object,
        "Object",
        "What follows belongs to the object with this number",
    ),
    sign(
        "end object id:",
        Object,
        "End of an object",
        "This object is done for this layer",
    ),
    sign(
        "PRINTING_ID:",
        Object,
        "Object",
        "What follows belongs to the object with this number, -1 being none",
    ),
    sign(
        "PRINTING:",
        Object,
        "Object",
        "What follows belongs to this object",
    ),
    sign(
        "WIPE_START",
        Feature,
        "Wiping",
        "The nozzle strokes over what it just laid while pulling filament back, to leave no blob",
    ),
    sign(
        "WIPE_END",
        Feature,
        "End of wiping",
        "The wiping stroke is over",
    ),
    sign(
        "WIPE_TOWER_START",
        Feature,
        "Prime tower",
        "The nozzle goes to the prime tower",
    ),
    sign(
        "WIPE_TOWER_END",
        Feature,
        "End of the prime tower",
        "The nozzle leaves the prime tower",
    ),
    sign(
        "CP TOOLCHANGE START",
        Feature,
        "Filament change",
        "The change to another filament begins",
    ),
    sign(
        "CP TOOLCHANGE END",
        Feature,
        "End of the filament change",
        "The next filament is in place",
    ),
    sign(
        "COLOR_CHANGE",
        Feature,
        "Colour change",
        "The print stops here for a filament of another colour",
    ),
    sign(
        "PAUSE_PRINT",
        Feature,
        "Planned pause",
        "The slicer was told to pause here",
    ),
    sign(
        "CUSTOM_GCODE",
        Feature,
        "Own G-code",
        "G-code somebody added to this layer follows",
    ),
    sign(
        "HEADER_BLOCK_START",
        Settings,
        "File header",
        "A summary of the print, for programs that show the file, follows",
    ),
    sign(
        "HEADER_BLOCK_END",
        Settings,
        "End of the file header",
        "The summary of the print ends",
    ),
    sign(
        "CONFIG_BLOCK_START",
        Settings,
        "Slicer settings",
        "The settings this was sliced with follow, so that the slicer can read them back",
    ),
    sign(
        "CONFIG_BLOCK_END",
        Settings,
        "End of the slicer settings",
        "The settings this was sliced with end",
    ),
    sign(
        "EXECUTABLE_BLOCK_START",
        Settings,
        "Instructions",
        "The part the printer carries out begins",
    ),
    sign(
        "EXECUTABLE_BLOCK_END",
        Settings,
        "End of the instructions",
        "The part the printer carries out ends",
    ),
    sign(
        "THUMBNAIL_BLOCK_START",
        Picture,
        "Pictures",
        "Pictures of the print follow, stored as text",
    ),
    sign(
        "THUMBNAIL_BLOCK_END",
        Picture,
        "End of the pictures",
        "The pictures of the print end",
    ),
    sign(
        "FLAVOR:",
        Settings,
        "G-code dialect",
        "The kind of firmware the slicer wrote this for",
    ),
    sign(
        "TIME:",
        Settings,
        "Printing time",
        "How long the slicer thinks the whole print takes",
    )
    .in_unit(Unit::Seconds),
    sign(
        "TARGET_MACHINE.NAME:",
        Settings,
        "Printer",
        "The printer this was sliced for",
    ),
    sign(
        "Filament used:",
        Settings,
        "Filament needed",
        "How much filament the print takes",
    ),
    sign(
        "Layer height:",
        Settings,
        "Layer height",
        "How thick each layer is",
    )
    .in_unit(Unit::Millimetres),
];

#[derive(Debug, PartialEq, Eq)]
pub struct FeatureText {
    pub title: &'static str,
    pub summary: &'static str,
    pub details: &'static str,
    names: &'static str,
}

const fn feature(
    title: &'static str,
    names: &'static str,
    summary: &'static str,
    details: &'static str,
) -> FeatureText {
    FeatureText {
        title,
        summary,
        details,
        names,
    }
}

static FEATURES: [FeatureText; 25] = [
    feature(
        "Outer wall",
        "outer wall|external perimeter|wall outer|outer perimeter|shell|shells",
        "The outermost line of the part, the one you see and touch",
        "It is printed slower than the rest, since every flaw in it shows and it sets the size of the part.",
    ),
    feature(
        "Inner wall",
        "inner wall|perimeter|wall inner|inner perimeter|internal perimeter",
        "The lines behind the outer wall",
        "More of them make the part stronger. They are printed faster than the outer wall.",
    ),
    feature(
        "Overhanging wall",
        "overhang wall|overhang perimeter",
        "A wall that reaches out over the layer below",
        "It is printed slowly and with much cooling, so that it does not droop.",
    ),
    feature(
        "Thin wall",
        "thin wall",
        "A single line where the part is too thin for two",
        "",
    ),
    feature(
        "Gap fill",
        "gap fill|gap infill",
        "Short lines that fill what is left between walls",
        "",
    ),
    feature(
        "Sparse infill",
        "sparse infill|internal infill|fill|infill|sparse",
        "The loose pattern inside the part, which holds it up without making it solid",
        "Its density in percent is the infill set in the slicer. More makes the part heavier and stronger and takes longer.",
    ),
    feature(
        "Solid infill",
        "solid infill|internal solid infill|solid fill|solid layer|solid|floating vertical shell",
        "A layer without gaps inside the part",
        "It closes the pattern below before the top, or strengthens thin places.",
    ),
    feature(
        "Top surface",
        "top surface|top solid infill|top fill",
        "The topmost layer, the one you see from above",
        "",
    ),
    feature(
        "Bottom surface",
        "bottom surface|bottom solid infill|bottom fill",
        "The first layer that closes the part from below",
        "",
    ),
    feature(
        "Top or bottom",
        "skin",
        "A closed layer at the top or bottom of the part",
        "Cura calls both skin.",
    ),
    feature(
        "Bridge",
        "bridge|bridge infill|internal bridge|internal bridge infill|bridging",
        "Lines strung through the air from one side to the other",
        "They are printed with much cooling and pulled a little, so that they stay straight without support.",
    ),
    feature(
        "Ironing",
        "ironing",
        "The hot nozzle strokes over a finished top once more, almost without filament",
        "It melts the lines together and makes the surface smooth, and takes a good while.",
    ),
    feature(
        "Skirt",
        "skirt|skirt brim",
        "A line around the part that does not touch it",
        "It gets the filament flowing and shows whether the first layer sticks. It is thrown away. Some slicers give a brim this name too.",
    ),
    feature(
        "Brim",
        "brim",
        "Extra lines around the foot of the part, joined to it",
        "They hold its edges down so that it does not come loose or curl up. They are broken off afterwards.",
    ),
    feature(
        "Raft",
        "raft",
        "A plate printed below the part, which stands on it",
        "It helps on a bed nothing sticks to, and is peeled off afterwards.",
    ),
    feature(
        "Support",
        "support|support material|support infill|support skirt|support base",
        "A scaffold below parts that would otherwise hang in the air",
        "It is taken off afterwards.",
    ),
    feature(
        "Support interface",
        "support interface|support material interface|dense support",
        "The dense top of a support, right under the part",
        "It makes the underside neater and the support easier to take off.",
    ),
    feature(
        "Support transition",
        "support transition",
        "The layers where a support changes from loose to dense",
        "",
    ),
    feature(
        "Prime tower",
        "prime tower|wipe tower|prime pillar",
        "A small tower beside the part where the nozzle flushes out the last filament",
        "It is needed when a print changes filament, so that colours do not mix in the part.",
    ),
    feature(
        "Ooze shield",
        "ooze shield|draft shield",
        "A thin wall around the part",
        "It catches drops from a nozzle that waits, or keeps draughts away.",
    ),
    feature(
        "Flushing",
        "flush|purge",
        "Filament pushed out until only the new colour comes",
        "",
    ),
    feature(
        "Milling",
        "mill",
        "A cutting pass over the printed wall",
        "",
    ),
    feature(
        "Own G-code",
        "custom",
        "Start code, end code or whatever else was written into the slicer's settings",
        "None of it is part of the printed object.",
    ),
    feature(
        "Several kinds",
        "multiple|mixed",
        "Lines of more than one kind",
        "",
    ),
    feature(
        "Nothing said",
        "undefined|unknown|none",
        "The slicer does not say what these lines are",
        "",
    ),
];

pub fn read(comment: &[u8]) -> Option<Mark<'_>> {
    let text = str::from_utf8(comment).ok()?;
    let written = text.trim_start_matches(';').trim();

    if let Some(size) = PICTURE_BEGINS
        .iter()
        .find_map(|begin| written.strip_prefix(begin))
    {
        return Some(Mark::PictureBegins {
            size: size.split(' ').next().unwrap_or_default(),
        });
    }

    if PICTURE_ENDS.contains(&written) {
        return Some(Mark::PictureEnds);
    }

    if let Some(name) = FEATURE_PREFIXES
        .iter()
        .find_map(|prefix| written.strip_prefix(prefix))
    {
        return Some(Mark::Feature(name.trim()));
    }

    if written.starts_with(SETTINGS_IN_PIECES) {
        return Some(Mark::SettingsInPieces);
    }

    SIGNS
        .iter()
        .find_map(|sign| sign.read(written))
        .or_else(|| numbered_layer(written))
        .or_else(|| setting(comment, written))
}

fn numbered_layer(written: &str) -> Option<Mark<'_>> {
    static NUMBERED: Sign = sign(
        "layer ",
        Layer,
        "Next layer",
        "The layer with this number begins, counted from 1",
    );

    let rest = written.strip_prefix(NUMBERED.written)?;
    let (number, _) = rest.split_once(", Z = ")?;

    number
        .bytes()
        .all(|byte| byte.is_ascii_digit())
        .then_some(Mark::Sign(&NUMBERED, rest))
}

fn setting<'a>(comment: &[u8], written: &'a str) -> Option<Mark<'a>> {
    if let Some((name, value)) = written.split_once(" = ") {
        return Some(Mark::Setting { name, value });
    }

    let (name, value) = written.split_once(',')?;

    (comment.starts_with(INDENTED_SETTING)
        && !name.is_empty()
        && name.bytes().all(|byte| byte.is_ascii_alphanumeric()))
    .then_some(Mark::Setting { name, value })
}

pub fn is_picture_data(comment: &[u8]) -> bool {
    let data = comment.strip_prefix(b";").unwrap_or(comment).trim_ascii();

    data.iter()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'='))
}

pub fn feature_called(name: &str) -> Option<&'static FeatureText> {
    if name.len() > LONGEST_FEATURE_NAME {
        return None;
    }

    let plain = name.to_ascii_lowercase().replace(['-', '_', '/'], " ");

    FEATURES
        .iter()
        .find(|feature| feature.names.split('|').any(|known| known == plain))
}
