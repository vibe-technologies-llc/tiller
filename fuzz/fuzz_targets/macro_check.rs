#![no_main]
#![cfg_attr(fuzzing, feature(alloc_error_hook))]

use std::{alloc::System, panic, sync::LazyLock};

use cap::Cap;
use libfuzzer_sys::{Corpus, fuzz_target};
use serde_json::{Value, json};
use tiller_fuzz::{assert_places_are_in_the_text, on_two_sides};
use tiller_gcode::{
    check::{Printer, Rendering, Report, Tests, check_macro, render_macro},
    language::Reference,
};

use crate::shared::settings;

#[allow(dead_code)]
#[path = "../../crates/tiller-gcode/tests/gcode/check/shared.rs"]
mod shared;

const NAME: &str = "TRIED";
const VARIABLE_ENDS: &str = "\n====\n";
const AS_MUCH_AS_TILLERD_ALLOWS: usize = 64 * 1024 * 1024;

#[global_allocator]
static MEMORY: Cap<System> = Cap::new(System, usize::MAX);

static REFERENCE: LazyLock<Reference> = LazyLock::new(|| {
    #[cfg(fuzzing)]
    std::alloc::set_alloc_error_hook(|_| panic::resume_unwind(Box::new(MemoryRanOut)));

    Reference::default()
});

struct MemoryRanOut;

fn render_within_bounds(gcode: &str, settings: &Value) -> Option<Rendering> {
    let limit = MEMORY.allocated() + AS_MUCH_AS_TILLERD_ALLOWS;

    MEMORY.set_limit(limit).unwrap();

    let rendered = panic::catch_unwind(|| render_macro(NAME, gcode, settings));

    MEMORY.set_limit(usize::MAX).unwrap();

    match rendered {
        Ok(rendering) => Some(rendering),
        Err(cause) if cause.is::<MemoryRanOut>() => None,
        Err(cause) => panic::resume_unwind(cause),
    }
}

fn check(gcode: &str, rendering: &Rendering, printer: &Printer) -> Report {
    let report = check_macro(gcode, rendering, &REFERENCE, printer, Tests::default());

    assert_places_are_in_the_text(gcode.as_bytes(), &report.findings);

    report
}

fuzz_target!(|text: &str| -> Corpus {
    LazyLock::force(&REFERENCE);

    let (variable, gcode) = on_two_sides(text, VARIABLE_ENDS);
    let mut settings = settings();

    settings[format!("gcode_macro {NAME}")] = json!({"gcode": gcode, "variable_x": variable});

    let printer = Printer::from_settings(&settings);
    let plain = check(gcode, &Rendering::NotHere, &printer);

    let Some(rendering) = render_within_bounds(gcode, &settings) else {
        return Corpus::Reject;
    };

    let tried = check(gcode, &rendering, &printer);

    assert!(tried.findings.len() >= plain.findings.len());

    Corpus::Keep
});
