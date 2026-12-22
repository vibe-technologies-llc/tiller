use tiller_protocol::calls::machine::SdCard;

use crate::tree::{Tree, hex};

const CARD: &str = "sys/block/mmcblk0";
const BYTES_IN_A_SECTOR: u64 = 512;
const MANUFACTURERS: [(u64, &str); 3] = [(0x03, "Sandisk"), (0x1b, "Samsung"), (0x74, "PNY")];

pub fn read(tree: &Tree) -> SdCard {
    let told = |name: &str| tree.line(format!("{CARD}/device/{name}"));

    let Some(manufacturer) = told("manfid").as_deref().and_then(hex) else {
        return SdCard::default();
    };

    let known = MANUFACTURERS.iter().find(|(id, _)| *id == manufacturer);
    let revision = |name| {
        tree.hex(format!("{CARD}/device/{name}"))
            .unwrap_or_default()
    };
    let bytes = tree
        .number::<u64>(format!("{CARD}/size"))
        .map(|sectors| sectors * BYTES_IN_A_SECTOR);

    SdCard {
        manufacturer_id: Some(format!("{manufacturer:02x}")),
        manufacturer: Some(known.map_or("Unknown", |(_, name)| name).to_owned()),
        oem_id: tree
            .hex(format!("{CARD}/device/oemid"))
            .map(|id| format!("{id:04x}")),
        product_name: told("name"),
        product_revision: Some(format!("{}.{}", revision("hwrev"), revision("fwrev"))),
        serial_number: tree
            .hex(format!("{CARD}/device/serial"))
            .map(|serial| format!("{serial:08x}")),
        manufacturer_date: told("date").map(|date| date.trim_start_matches('0').to_owned()),
        capacity: Some(bytes.map_or_else(|| "Unknown".to_owned(), capacity)),
        total_bytes: Some(bytes.unwrap_or_default()),
    }
}

#[allow(clippy::cast_precision_loss)]
fn capacity(bytes: u64) -> String {
    let mut amount = bytes as f64 / 1024.0 / 1024.0;
    let mut unit = "MiB";

    for larger in ["GiB", "TiB"] {
        if amount >= 1024.0 {
            amount /= 1024.0;
            unit = larger;
        }
    }

    format!("{amount:.1} {unit}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_capacity_is_told_in_the_unit_that_fits() {
        assert_eq!(capacity(1_977_614_336), "1.8 GiB");
        assert_eq!(capacity(31_914_983_424), "29.7 GiB");
        assert_eq!(capacity(512 * 1024 * 1024), "512.0 MiB");
        assert_eq!(capacity(1_099_511_627_776), "1.0 TiB");
    }
}
