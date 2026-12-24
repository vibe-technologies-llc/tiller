mod blocks;
mod checker;
mod checks;
mod dry_run;
mod finding;
mod given;
mod limits;
mod macros;
mod notes;
mod on_their_own;
mod own_tests;
mod printer;
mod problem;
mod reach;
mod reading;
#[cfg(feature = "rendering")]
mod rendering;
mod report;
mod wording;

#[cfg(feature = "rendering")]
pub use self::rendering::render_macro;
pub use self::{
    checker::{Checker, Progress, check_file},
    checks::{Check, NeedsLimits},
    finding::{Certainty, Finding, Fix, Place, Severity},
    limits::{Area, Ends, ExtruderLimits, HeaterLimits, HomingOfZ, Limits},
    macros::{MacroReader, RenderedLine, Rendering, check_macro},
    on_their_own::check_lines,
    own_tests::{OwnTest, Tests},
    printer::Printer,
    problem::{ArcTrouble, Axis, ConfigProblem, HeatBound, Problem, TemplateTrouble},
    report::{Looked, Report, TriedOut},
};

pub const VERSION: u32 = 1;
