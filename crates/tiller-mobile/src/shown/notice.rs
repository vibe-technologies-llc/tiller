use tiller_client::Told;

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownNotice {
    pub id: u32,
    pub title: String,
    pub words: String,
}

impl From<&Told> for ShownNotice {
    fn from(told: &Told) -> Self {
        Self {
            id: told.id,
            title: told.title(),
            words: told.notice.words.clone(),
        }
    }
}
