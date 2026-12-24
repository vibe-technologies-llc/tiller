const HIGHEST_COUNT_TAKEN_FOR_ONE: u32 = 99;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Naming {
    pub proposed: String,
}

impl Naming {
    pub const TITLE: &str = "Save under another name";
    pub const NAME: &str = "New name";
    pub const SAVE: &str = "Save";

    pub(super) fn beside(name: &str) -> Self {
        let (stem, extension) = name.rfind('.').map_or((name, ""), |dot| name.split_at(dot));

        let counted = stem.rsplit_once('-').and_then(|(before, count)| {
            let count: u32 = count.parse().ok()?;

            (2..=HIGHEST_COUNT_TAKEN_FOR_ONE)
                .contains(&count)
                .then_some((before, count + 1))
        });
        let (before, count) = counted.unwrap_or((stem, 2));

        Self {
            proposed: format!("{before}-{count}{extension}"),
        }
    }
}
