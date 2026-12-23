use std::{env, iter, path::PathBuf};

use serde_json::json;

use crate::folders::unusual_folder;

const WITHOUT_A_PATH: &str = "tiller";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Client {
    pub name: &'static str,
    pub place: &'static str,
    pub lines: String,
}

pub fn clients() -> Vec<Client> {
    let program = env::current_exe()
        .ok()
        .map_or_else(|| PathBuf::from(WITHOUT_A_PATH), without_its_deletion);

    let folder = unusual_folder().map(|folder| folder.to_string_lossy().into_owned());

    for_the_program(&program.to_string_lossy(), folder.as_deref())
}

fn without_its_deletion(path: PathBuf) -> PathBuf {
    path.to_str()
        .and_then(|path| path.strip_suffix(" (deleted)"))
        .map(PathBuf::from)
        .unwrap_or(path)
}

fn for_the_program(program: &str, folder: Option<&str>) -> Vec<Client> {
    let arguments: Vec<_> = iter::once("mcp")
        .chain(folder.into_iter().flat_map(|folder| ["--folder", folder]))
        .collect();
    let started = json!({"command": program, "args": arguments});
    let typed = iter::once(program)
        .chain(arguments)
        .map(quoted)
        .collect::<Vec<_>>()
        .join(" ");

    vec![
        Client {
            name: "Claude Code",
            place: "In a terminal",
            lines: format!("claude mcp add tiller -- {typed}"),
        },
        Client {
            name: "Codex",
            place: "In a terminal",
            lines: format!("codex mcp add tiller -- {typed}"),
        },
        Client {
            name: "VS Code",
            place: "In .vscode/mcp.json",
            lines: format!("{:#}", json!({"servers": {"tiller": started.clone()}})),
        },
        Client {
            name: "Claude Desktop, Cursor and most others",
            place: "In the client's own configuration file",
            lines: format!("{:#}", json!({"mcpServers": {"tiller": started}})),
        },
    ]
}

fn quoted(program: &str) -> String {
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || "/._-:\\".contains(letter);

    if program.chars().all(is_plain) {
        program.to_owned()
    } else {
        format!("\"{program}\"")
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    #[test]
    fn every_client_starts_this_very_program() {
        let clients = for_the_program(r"C:\Program Files\tiller.exe", None);
        let vscode: Value = serde_json::from_str(&clients[2].lines).unwrap();
        let others: Value = serde_json::from_str(&clients[3].lines).unwrap();

        assert_eq!(
            clients[0].lines,
            "claude mcp add tiller -- \"C:\\Program Files\\tiller.exe\" mcp"
        );
        assert_eq!(vscode["servers"]["tiller"]["args"][0], "mcp");
        assert_eq!(
            others["mcpServers"]["tiller"]["command"],
            r"C:\Program Files\tiller.exe"
        );
    }
    #[test]
    fn settings_in_an_unusual_place_are_named_since_a_client_drops_the_environment() {
        let clients = for_the_program("/usr/bin/tiller", Some("/elsewhere/tiller"));
        let others: Value = serde_json::from_str(&clients[3].lines).unwrap();

        assert_eq!(
            clients[1].lines,
            "codex mcp add tiller -- /usr/bin/tiller mcp --folder /elsewhere/tiller"
        );
        assert_eq!(
            others["mcpServers"]["tiller"]["args"],
            json!(["mcp", "--folder", "/elsewhere/tiller"])
        );
    }
}
