use tiller_protocol::calls::files::GcodeDetails;

use crate::prices::key_of;

const BETWEEN_NAMES: [char; 2] = [';', ','];
const AROUND_NAMES: [char; 4] = ['[', ']', '"', ' '];

pub fn kinds(details: &GcodeDetails) -> Option<String> {
    let mut used: Vec<_> = used(details).into_iter().map(|(kind, _)| kind).collect();

    used.sort_by_cached_key(|kind| (key_of(kind), *kind));
    used.dedup_by_key(|kind| key_of(kind));
    (!used.is_empty()).then(|| used.join(" + "))
}

pub fn names(details: &GcodeDetails) -> Option<String> {
    let mut names = names_in(details.filament_name.as_deref()?);

    names.dedup();
    (!names.is_empty()).then(|| names.join(", "))
}

pub fn used(details: &GcodeDetails) -> Vec<(&str, Option<f64>)> {
    let kinds = names_in(details.filament_type.as_deref().unwrap_or_default());
    let weights = details.filament_weights.as_deref().unwrap_or_default();

    let tells_what_was_used =
        weights.len() == kinds.len() && weights.iter().any(|weight| *weight > 0.0);

    if !tells_what_was_used {
        return kinds.into_iter().map(|kind| (kind, None)).collect();
    }

    kinds
        .into_iter()
        .zip(weights)
        .filter(|(_, weight)| **weight > 0.0)
        .map(|(kind, weight)| (kind, Some(*weight)))
        .collect()
}

fn names_in(text: &str) -> Vec<&str> {
    let is_a_list = text.starts_with('[');
    let parts: Vec<_> = if is_a_list {
        text.split("\",").collect()
    } else {
        text.split(BETWEEN_NAMES).collect()
    };

    parts
        .into_iter()
        .map(|name| name.trim_matches(AROUND_NAMES))
        .filter(|name| !name.is_empty())
        .collect()
}
