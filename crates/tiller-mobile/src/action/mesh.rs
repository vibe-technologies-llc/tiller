use tiller_client::{MeshDeed, ProbeWay};

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterMeshDeed {
    Measure {
        profile: String,
        way: PrinterProbeWay,
    },
    Load {
        profile: String,
    },
    SaveAs {
        profile: String,
    },
    Remove {
        profile: String,
    },
    Clear,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterProbeWay {
    Usual,
    Scan,
    FastScan,
}

impl From<PrinterProbeWay> for ProbeWay {
    fn from(way: PrinterProbeWay) -> Self {
        match way {
            PrinterProbeWay::Usual => Self::Usual,
            PrinterProbeWay::Scan => Self::Scan,
            PrinterProbeWay::FastScan => Self::FastScan,
        }
    }
}

impl From<ProbeWay> for PrinterProbeWay {
    fn from(way: ProbeWay) -> Self {
        match way {
            ProbeWay::Usual => Self::Usual,
            ProbeWay::Scan => Self::Scan,
            ProbeWay::FastScan => Self::FastScan,
        }
    }
}

impl From<PrinterMeshDeed> for MeshDeed {
    fn from(deed: PrinterMeshDeed) -> Self {
        match deed {
            PrinterMeshDeed::Measure { profile, way } => Self::Measure {
                profile,
                way: way.into(),
            },

            PrinterMeshDeed::Load { profile } => Self::Load { profile },
            PrinterMeshDeed::SaveAs { profile } => Self::SaveAs { profile },
            PrinterMeshDeed::Remove { profile } => Self::Remove { profile },
            PrinterMeshDeed::Clear => Self::Clear,
        }
    }
}

impl From<MeshDeed> for PrinterMeshDeed {
    fn from(deed: MeshDeed) -> Self {
        match deed {
            MeshDeed::Measure { profile, way } => Self::Measure {
                profile,
                way: way.into(),
            },

            MeshDeed::Load { profile } => Self::Load { profile },
            MeshDeed::SaveAs { profile } => Self::SaveAs { profile },
            MeshDeed::Remove { profile } => Self::Remove { profile },
            MeshDeed::Clear => Self::Clear,
        }
    }
}
