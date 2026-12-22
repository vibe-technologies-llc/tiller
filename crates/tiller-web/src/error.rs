use thiserror::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum LinkError {
    #[error("the browser does not allow this connection")]
    NotAllowed,
    #[error("the server could not be reached")]
    Unreachable,
    #[error("the server did not answer in time")]
    TimedOut,
    #[error("the server closed the connection")]
    ServerLeft,
    #[error("the connection broke")]
    Broken,
    #[error("the server fell silent")]
    Silent,
    #[error("the server stopped taking what is sent to it")]
    NotReading,
}

impl LinkError {
    pub fn sentence(self) -> String {
        let words = self.to_string();
        let mut characters = words.chars();

        characters.next().map_or_else(String::new, |first| {
            first
                .to_uppercase()
                .chain(characters)
                .chain(['.'])
                .collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_problem_reads_as_a_sentence() {
        assert_eq!(LinkError::Silent.sentence(), "The server fell silent.");
    }
}
