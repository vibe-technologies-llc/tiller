pub mod bar_chart;
pub mod button;
pub mod card;
pub mod changed_lines;
pub mod choice;
pub mod command_line;
pub mod completions;
pub mod dialog;
pub mod empty;
pub mod figures;
pub mod glow;
pub mod icon;
pub mod list;
pub mod log;
pub mod long_name;
pub mod menu;
pub mod number_field;
pub mod option_list;
pub mod picture;
pub mod plot;
pub mod progress;
pub mod qr;
pub mod ranking;
pub mod say_once;
pub mod search_field;
pub mod slider;
pub mod switch;
pub mod tabs;
pub mod target_field;
pub mod text_field;
pub mod tick;
pub mod toast;
pub mod toggle;
pub mod tooltip;

use std::sync::atomic::{AtomicU32, Ordering};

use tiller_client::Tone;

static LAST_ID: AtomicU32 = AtomicU32::new(0);

pub fn fresh_id(kind: &str) -> String {
    format!("{kind}-{}", LAST_ID.fetch_add(1, Ordering::Relaxed))
}

pub fn toned(tone: Tone) -> &'static str {
    match tone {
        Tone::Quiet => "quiet",
        Tone::Good => "good",
        Tone::Warning => "warning",
        Tone::Danger => "danger",
    }
}
