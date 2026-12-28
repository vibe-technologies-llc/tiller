use super::PartList;
use crate::PrintedObject;

const FEW: [(&str, bool, bool); 3] = [
    ("BENCHY.STL_ID_0_COPY_0", true, false),
    ("BENCHY.STL_ID_0_COPY_1", false, true),
    (
        "a_rather_long_name_of_a_bracket_for_the_shelf_v12.stl_id_3_copy_0",
        false,
        false,
    ),
];
const MANY: usize = 12;

impl PartList {
    pub fn examples() -> [Self; 2] {
        let few = FEW
            .iter()
            .map(|&(name, is_current, is_excluded)| part(name, is_current, is_excluded));
        let many = (1..=MANY).map(|number| part(&format!("CLIP_{number}"), false, false));

        [
            Self::listing(&few.collect::<Vec<_>>()),
            Self::listing(&many.collect::<Vec<_>>()),
        ]
    }
}

fn part(name: &str, is_current: bool, is_excluded: bool) -> PrintedObject {
    PrintedObject {
        name: name.to_owned(),
        center: None,
        outline: Vec::new(),
        is_excluded,
        is_current,
    }
}
