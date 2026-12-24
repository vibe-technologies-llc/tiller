use crate::reply::Reply;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Due,
    Asked,
    Read,
    Absent,
    Failed(String),
}

#[derive(Debug)]
pub struct Part<T> {
    stage: Stage,
    told: Option<T>,
}

impl<T> Default for Part<T> {
    fn default() -> Self {
        Self {
            stage: Stage::Due,
            told: None,
        }
    }
}

impl<T: PartialEq> Part<T> {
    pub fn told(&self) -> Option<&T> {
        self.told.as_ref()
    }

    pub fn told_mut(&mut self) -> Option<&mut T> {
        self.told.as_mut()
    }

    pub fn is_absent(&self) -> bool {
        self.stage == Stage::Absent
    }

    pub fn problem(&self) -> Option<&str> {
        match &self.stage {
            Stage::Failed(words) => Some(words),
            _ => None,
        }
    }

    pub fn is_due(&self) -> bool {
        self.stage == Stage::Due
    }

    pub fn is_asked(&mut self) {
        self.stage = Stage::Asked;
    }

    pub fn is_read_again(&mut self) {
        self.stage = Stage::Due;
    }

    pub fn is_not_served(&mut self) -> bool {
        self.became(Stage::Absent, None)
    }

    pub fn took(&mut self, reply: Reply<T>) -> bool {
        match reply {
            Reply::Told(told) => self.became(Stage::Read, Some(told)),
            Reply::NotServed => self.is_not_served(),
            Reply::Failed(words) => self.became(Stage::Failed(words), None),
        }
    }

    fn became(&mut self, stage: Stage, told: Option<T>) -> bool {
        let is_new = self.told != told || self.stage != stage && stage != Stage::Read;

        self.stage = stage;
        self.told = told;
        is_new
    }
}
