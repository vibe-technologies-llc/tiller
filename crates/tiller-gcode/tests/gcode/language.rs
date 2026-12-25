mod colouring;
mod explaining;
mod finding;
mod formatting;
mod klipper;
mod large_file;
pub(crate) mod lines;
mod reference;

use std::sync::LazyLock;

use tiller_gcode::language::Reference;

static REFERENCE: LazyLock<Reference> = LazyLock::new(Reference::default);
