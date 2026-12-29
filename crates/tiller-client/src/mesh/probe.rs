use tiller_protocol::objects::BED_MESH;

use super::ProbeWay;
use crate::Printer;

const CARTOGRAPHER: &str = "cartographer";
const SCANNER: &str = "scanner";
const EDDY_PROBE: &str = "probe_eddy_current";
const PROBES_OF_OTHER_NAMES: [&str; 6] = [
    "bltouch",
    "smart_effector",
    "beacon",
    CARTOGRAPHER,
    SCANNER,
    "bdsensor",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    None,
    Ordinary,
    Eddy,
    Cartographer,
    Scanner { is_round: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BedContact {
    Manual,
    Points,
    Scan,
}

impl Probe {
    pub fn of(printer: &Printer) -> Self {
        let mut names = sections(printer).peekable();

        if names.peek().is_none() {
            return Self::Ordinary;
        }

        let mut is_scanner = false;
        let mut is_eddy = false;
        let mut has_probe = printer.has("probe");

        for section in names {
            if section == CARTOGRAPHER {
                return Self::Cartographer;
            }

            if section == SCANNER {
                is_scanner = true;
            }

            if section == EDDY_PROBE {
                is_eddy = true;
            }

            if section.contains("probe") || PROBES_OF_OTHER_NAMES.contains(&section) {
                has_probe = true;
            }
        }

        if is_scanner {
            Self::Scanner {
                is_round: has_mesh_radius(printer),
            }
        } else if is_eddy {
            Self::Eddy
        } else if has_probe {
            Self::Ordinary
        } else {
            Self::None
        }
    }

    pub fn ways(self) -> &'static [ProbeWay] {
        match self {
            Self::Eddy => &[ProbeWay::Usual, ProbeWay::Scan, ProbeWay::FastScan],
            Self::Cartographer | Self::Scanner { is_round: false } => &[ProbeWay::Scan],
            Self::None | Self::Ordinary | Self::Scanner { is_round: true } => &[ProbeWay::Usual],
        }
    }

    pub fn usual(self) -> ProbeWay {
        self.ways()[0]
    }

    pub fn method(self, way: ProbeWay) -> Option<&'static str> {
        match (self, way) {
            (Self::Cartographer | Self::Scanner { is_round: false }, ProbeWay::Scan)
            | (_, ProbeWay::Usual) => None,
            (_, ProbeWay::Scan) => Some("scan"),
            (_, ProbeWay::FastScan) => Some("rapid_scan"),
        }
    }

    pub fn contact(self) -> BedContact {
        match self {
            Self::None => BedContact::Manual,
            Self::Cartographer | Self::Scanner { is_round: false } => BedContact::Scan,
            Self::Ordinary | Self::Eddy | Self::Scanner { is_round: true } => BedContact::Points,
        }
    }

    pub fn scans_by_default(self) -> bool {
        self.contact() == BedContact::Scan
    }
}

fn sections(printer: &Printer) -> impl Iterator<Item = &str> {
    printer
        .raw("configfile")
        .and_then(|configfile| configfile.get("settings")?.as_object())
        .into_iter()
        .flat_map(|settings| settings.keys())
        .filter_map(|section| section.split_whitespace().next())
}

fn has_mesh_radius(printer: &Printer) -> bool {
    printer
        .raw("configfile")
        .and_then(|configfile| {
            configfile
                .get("settings")?
                .get(BED_MESH)?
                .get("mesh_radius")
        })
        .is_some_and(|radius| !radius.is_null())
}
