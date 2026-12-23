use tiller_protocol::objects;

pub fn display_name(object: &str) -> String {
    match object {
        objects::HEATER_BED => return "Bed".to_owned(),
        objects::FAN => return "Part fan".to_owned(),
        _ => {}
    }

    match extruder_number(object) {
        Some("") => "Extruder".to_owned(),
        Some(number) => format!("Extruder {number}"),
        None => humanised(given_name(object).unwrap_or(object)),
    }
}

pub fn kind(object: &str) -> &str {
    object
        .split_once(' ')
        .map_or(object, |(kind, _)| kind.trim_end())
}

pub fn given_name(object: &str) -> Option<&str> {
    object.split_once(' ').map(|(_, name)| name.trim_start())
}

pub fn is_extruder(object: &str) -> bool {
    extruder_number(object).is_some()
}

fn extruder_number(object: &str) -> Option<&str> {
    object
        .strip_prefix(objects::EXTRUDER)
        .filter(|number| number.chars().all(|digit| digit.is_ascii_digit()))
}

fn humanised(name: &str) -> String {
    let words: Vec<_> = name
        .split(|character: char| character == '_' || character.is_whitespace())
        .filter(|word| !word.is_empty())
        .collect();
    let joined = words.join(" ");
    let mut characters = joined.chars();

    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => name.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn objects_are_named_as_people_would() {
        let named = [
            ("heater_bed", "Bed"),
            ("fan", "Part fan"),
            ("extruder", "Extruder"),
            ("extruder1", "Extruder 1"),
            ("heater_generic chamber_heater", "Chamber heater"),
            ("temperature_sensor RPi", "RPi"),
            ("heater_fan __", "__"),
            ("extruder_stepper left", "Left"),
            ("output_pin case_light", "Case light"),
            ("neopixel toolhead", "Toolhead"),
        ];

        for (object, name) in named {
            assert_eq!(display_name(object), name);
        }
    }
}
