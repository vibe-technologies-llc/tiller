use serde_json::{Map, Value, json};

type Field = (&'static str, Value);

pub fn an_object(required: &[&str], fields: &[Field]) -> Value {
    let properties: Map<String, Value> = fields
        .iter()
        .map(|(name, schema)| ((*name).to_owned(), schema.clone()))
        .collect();
    let mut schema = json!({
        "type": "object",
        "properties": properties,
        "additionalProperties": false
    });

    if !required.is_empty() {
        schema["required"] = json!(required);
    }

    schema
}

pub fn a_text(description: &str) -> Value {
    json!({"type": "string", "description": description})
}

pub fn a_number(description: &str) -> Value {
    json!({"type": "number", "minimum": 0, "description": description})
}

pub fn a_count(description: &str, least: usize, most: usize, usual: usize) -> Value {
    json!({
        "type": "integer",
        "minimum": least,
        "maximum": most,
        "default": usual,
        "description": description
    })
}

pub fn a_choice(description: &str, names: &[&str], usual: &str) -> Value {
    json!({"type": "string", "enum": names, "default": usual, "description": description})
}

pub fn a_start() -> Value {
    json!({
        "type": "integer",
        "minimum": 0,
        "default": 0,
        "description": "How many to pass over, for the next page."
    })
}

pub fn root() -> Field {
    (
        "root",
        a_choice(
            "`gcodes` for print files, `config` for Klipper's configuration.",
            &["gcodes", "config"],
            "gcodes",
        ),
    )
}

pub fn root_required() -> Field {
    (
        "root",
        json!({
            "type": "string",
            "enum": ["gcodes", "config"],
            "description": "`gcodes` for print files, `config` for macros."
        }),
    )
}

pub fn printer_optional() -> Field {
    (
        "printer",
        a_text(
            "The printer's name from list_printers. Left out, the one that is open in tiller's window.",
        ),
    )
}

pub fn printer_required() -> Field {
    (
        "printer",
        a_text("The name of the printer you mean, from list_printers."),
    )
}

pub fn printer_to_stop() -> Field {
    (
        "printer",
        a_text(
            "The name of the printer to stop, from list_printers. May be left out only if there is \
             just one.",
        ),
    )
}
