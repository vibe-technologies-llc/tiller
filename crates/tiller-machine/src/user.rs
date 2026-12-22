use std::{env, path::Path};

use crate::tree::Tree;

pub fn name(tree: &Tree, id: u32) -> String {
    let accounts = tree.text("etc/passwd").unwrap_or_default();
    let id = id.to_string();

    accounts
        .lines()
        .map(|account| account.split(':').collect::<Vec<_>>())
        .find(|account| account.get(2) == Some(&&*id))
        .map(|account| account[0].to_owned())
        .or_else(|| env::var("USER").ok())
        .unwrap_or(id)
}

pub fn unit_of(tree: &Tree, process: impl AsRef<Path>) -> Option<String> {
    let groups = tree.text(Path::new("proc").join(process).join("cgroup"))?;

    groups.lines().find_map(|line| {
        let (_, group) = line.split_once(':')?;
        let (controllers, path) = group.split_once(':')?;
        let is_systemds = matches!(controllers, "" | "name=systemd");
        let is_a_persons = path.split('/').any(|part| part.starts_with("user@"));

        if !is_systemds || is_a_persons {
            return None;
        }

        path.rsplit('/')
            .find_map(|part| part.strip_suffix(".service"))
            .map(str::to_owned)
    })
}
