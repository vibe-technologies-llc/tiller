use serde_json::{Value, json};

struct Prompt {
    name: &'static str,
    title: &'static str,
    description: &'static str,
    file: Option<&'static str>,
    text: &'static str,
}

const FILE: &str = "{file}";
const LONGEST_FILE: usize = 300;

const PROMPTS: [Prompt; 3] = [
    Prompt {
        name: "why_did_my_print_stop",
        title: "Why did my print stop?",
        description: "Finds out why a print stopped, failed or was paused, and what to do next.",
        file: None,
        text: "My print stopped and I want to know why. Look with tiller's tools before you \
               answer: get_printer_state for Klipper's error in full and the warnings, \
               read_console for what came right before, get_temperatures if a heater may be \
               involved, get_print_history to see how the last prints ended. Then tell me in \
               plain words what happened, what you are sure of and what you only suspect, and \
               what I should check on the machine myself, the most likely thing first. Do not \
               start, resume or restart anything unless I ask you to.",
    },
    Prompt {
        name: "is_this_file_right_for_my_printer",
        title: "Is this file right for my printer?",
        description: "Compares a print file with the printer that is open in tiller.",
        file: Some("The path of the print file, as in tiller. Left out, the newest one."),
        text: "Is this file right for my printer: {file}? Use get_file_details, which sets the \
               file beside what the printer can do, and check_file, which finds the lines that \
               this printer would refuse or that could do harm, and read the start of the file with read_file \
               to see its first commands. Compare the temperatures, the nozzle, the size and the \
               start macro with list_macros. Tell me what fits, what does not, and what you cannot \
               know from here, such as the filament that is loaded and whether the bed is clear. \
               Do not start it.",
    },
    Prompt {
        name: "look_my_printer_over",
        title: "Look my printer over",
        description: "Reads the state, the warnings, the mesh and the last prints, and sums up.",
        file: None,
        text: "Look my printer over with tiller's tools: get_printer_state, get_temperatures, \
               get_bed_mesh and get_print_history. Give me a short summary: whether it is ready, \
               warnings that matter and what they mean, how even the bed is, and whether the last \
               prints went well. Name at most three things worth doing, and change nothing.",
    },
];

pub fn list() -> Value {
    PROMPTS
        .iter()
        .map(|prompt| {
            let arguments: Vec<Value> = prompt
                .file
                .iter()
                .map(|words| json!({"name": "file", "description": words, "required": false}))
                .collect();

            json!({
                "name": prompt.name,
                "title": prompt.title,
                "description": prompt.description,
                "arguments": arguments
            })
        })
        .collect()
}

pub fn get(name: &str, arguments: &Value) -> Option<Value> {
    let prompt = PROMPTS.iter().find(|prompt| prompt.name == name)?;
    let file = arguments["file"]
        .as_str()
        .map(str::trim)
        .filter(|file| !file.is_empty() && file.len() <= LONGEST_FILE)
        .map_or_else(
            || "the newest one from list_files".to_owned(),
            |file| format!("{file:?}"),
        );

    Some(json!({
        "description": prompt.description,
        "messages": [{
            "role": "user",
            "content": {"type": "text", "text": prompt.text.replace(FILE, &file)}
        }]
    }))
}
