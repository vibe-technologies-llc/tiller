use super::Prices;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Awaited {
    #[default]
    Nothing,
    Answer,
    OutdatedAnswer,
}

#[derive(Debug)]
pub(crate) struct PriceReading {
    prices: Option<Prices>,
    problem: Option<String>,
    is_wanted: bool,
    awaited: Awaited,
}

impl Default for PriceReading {
    fn default() -> Self {
        Self {
            prices: None,
            problem: None,
            is_wanted: true,
            awaited: Awaited::Nothing,
        }
    }
}

impl PriceReading {
    pub fn prices(&self) -> Option<&Prices> {
        self.prices.as_ref()
    }

    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    pub fn look_again(&mut self) {
        self.is_wanted |= self.awaited == Awaited::Nothing;
    }

    pub fn were_changed(&mut self) {
        self.is_wanted = true;

        if self.awaited == Awaited::Answer {
            self.awaited = Awaited::OutdatedAnswer;
        }
    }

    pub fn lost(&mut self) {
        self.is_wanted = true;
        self.awaited = Awaited::Nothing;
    }

    pub fn asks(&mut self) -> bool {
        let asks = self.is_wanted && self.awaited == Awaited::Nothing;

        if asks {
            self.is_wanted = false;
            self.awaited = Awaited::Answer;
        }

        asks
    }

    pub fn took(&mut self, answer: Result<Prices, String>) -> bool {
        if std::mem::take(&mut self.awaited) != Awaited::Answer {
            return false;
        }

        let (prices, problem) = match answer {
            Ok(prices) => (Some(prices), None),
            Err(problem) => (self.prices.clone(), Some(problem)),
        };

        let is_news = self.prices != prices || self.problem != problem;

        self.prices = prices;
        self.problem = problem;
        is_news
    }
}
