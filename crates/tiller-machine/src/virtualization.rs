use tiller_protocol::calls::machine::Virtualization;

use crate::tree::Tree;

const NONE: &str = "none";
const UNKNOWN: &str = "unknown";
const CONTAINER: &str = "container";
const MACHINE: &str = "vm";

const MARKS: [(&str, &str); 2] = [(".dockerenv", "docker"), ("run/.containerenv", "podman")];
const IN_CONTROL_GROUPS: [(&str, &str); 3] = [
    ("docker", "docker"),
    ("lxc", "lxc"),
    ("kubepods", "kubernetes"),
];

const CONTAINERS: [&str; 12] = [
    "container-other",
    "docker",
    "lxc",
    "lxc-libvirt",
    "openvz",
    "podman",
    "pouch",
    "private-users",
    "proot",
    "rkt",
    "systemd-nspawn",
    "wsl",
];

pub fn container(tree: &Tree) -> Option<String> {
    let groups = tree.text("proc/1/cgroup").unwrap_or_default();

    tree.line("run/systemd/container")
        .or_else(|| {
            let (_, name) = MARKS.iter().find(|(mark, _)| tree.has(mark))?;

            Some((*name).to_owned())
        })
        .or_else(|| {
            let (_, name) = IN_CONTROL_GROUPS
                .iter()
                .find(|(part, _)| groups.contains(part))?;

            Some((*name).to_owned())
        })
}

pub fn read(tree: &Tree, told_by_systemd: Option<&str>) -> Virtualization {
    let (kind, name) = match (container(tree), told_by_systemd) {
        (Some(name), _) => (CONTAINER, name),
        (None, None) => (UNKNOWN, UNKNOWN.to_owned()),
        (None, Some("")) => (NONE, NONE.to_owned()),
        (None, Some(name)) if CONTAINERS.contains(&name) => (CONTAINER, name.to_owned()),
        (None, Some(name)) => (MACHINE, name.to_owned()),
    };

    Virtualization {
        virt_type: kind.to_owned(),
        virt_identifier: name,
    }
}

pub fn container_in(virtualization: Virtualization) -> Option<String> {
    (virtualization.virt_type == CONTAINER).then_some(virtualization.virt_identifier)
}
