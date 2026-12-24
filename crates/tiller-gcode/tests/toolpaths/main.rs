mod decoding;
mod hostile;
mod large_file;
mod layers;
mod places;

use tiller_gcode::{Step, ToolpathDecoder, Toolpaths};

const PLENTY: usize = 64 * 1024 * 1024;

fn decode(gcode: &str) -> Toolpaths {
    decode_within(gcode.as_bytes(), PLENTY)
}

fn decode_within(gcode: &[u8], most: usize) -> Toolpaths {
    let mut decoder = ToolpathDecoder::holding_at_most(most);

    decoder.read(gcode);
    decoder.finish()
}

fn steps(paths: &Toolpaths) -> Vec<Step> {
    (0..paths.layers().len())
        .flat_map(|layer| paths.steps(layer))
        .collect()
}

fn printed(paths: &Toolpaths) -> Vec<([f64; 3], [f64; 3])> {
    steps(paths)
        .into_iter()
        .filter(|step| step.prints)
        .map(|step| (step.from, step.to))
        .collect()
}
