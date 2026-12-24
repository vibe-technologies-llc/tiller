use crate::lines::LONGEST_LINE;

#[derive(Debug, Default)]
pub struct LineEnd {
    begun: Vec<u8>,
    is_too_long: bool,
}

impl LineEnd {
    pub fn is_empty(&self) -> bool {
        self.begun.is_empty() && !self.is_too_long
    }

    pub fn keep(&mut self, part: &[u8]) {
        if self.is_too_long || self.begun.len() + part.len() > LONGEST_LINE {
            self.is_too_long = true;
            self.begun.clear();
        } else {
            self.begun.extend_from_slice(part);
        }
    }

    pub fn take(&mut self) -> Option<Vec<u8>> {
        let line = std::mem::take(&mut self.begun);

        (!std::mem::take(&mut self.is_too_long)).then_some(line)
    }

    pub fn give_back(&mut self, mut line: Vec<u8>) {
        line.clear();
        self.begun = line;
    }
}
