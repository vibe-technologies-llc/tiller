#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    MayBe,
    AnotherPrinter,
    TellsNothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TheKey {
    AtOnce,
    WhenAsked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Staying {
    Unanswered,
    AnotherPrinter,
    AsksForAKeyAllOfASudden,
}

pub struct Relocation;

impl Relocation {
    pub const USE_IT: &str = "Use that address";
    pub const KEEP_THE_OLD: &str = "Keep the old one";
    pub const NOT_CHANGED: &str = "The address was not changed";
    pub const KEY_LEFT_BEHIND: &str = "The key did not move along";
    pub const PASS_LEFT_BEHIND: &str = "The sign-in at Cloudflare did not move along";

    pub fn offer(name: &str, address: &str) -> String {
        format!("{name} is now at {address}")
    }

    pub fn line(name: &str) -> String {
        format!("{name}, now at this address")
    }

    pub fn use_it_for(name: &str) -> String {
        format!("{} for {name}", Self::USE_IT)
    }

    pub fn left_behind(problem: &str) -> String {
        format!("{problem} tiller asks for it again.")
    }

    pub fn judge(
        verdict: Verdict,
        is_proven: bool,
        has_key: bool,
        has_pass: bool,
    ) -> Result<TheKey, Staying> {
        match verdict {
            Verdict::AnotherPrinter => Err(Staying::AnotherPrinter),
            Verdict::MayBe if is_proven => Ok(TheKey::AtOnce),
            Verdict::TellsNothing if !has_key && has_pass => Err(Staying::AsksForAKeyAllOfASudden),
            Verdict::MayBe | Verdict::TellsNothing => Ok(TheKey::WhenAsked),
        }
    }
}

impl Staying {
    pub fn words(self, name: &str, address: &str) -> String {
        match self {
            Self::Unanswered => {
                format!("{name} did not answer at {address}, so nothing was changed.")
            }

            Self::AnotherPrinter => format!(
                "What answers at {address} does not look like {name}, so nothing was changed."
            ),

            Self::AsksForAKeyAllOfASudden => format!(
                "What answers at {address} asks for a key, which {name} never did, so nothing \
                 was changed."
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_printer_that_shows_itself_gets_the_key_without_asking() {
        let judged =
            |verdict, is_proven, has_key| Relocation::judge(verdict, is_proven, has_key, true);

        assert_eq!(judged(Verdict::MayBe, true, true), Ok(TheKey::AtOnce));
        assert_eq!(judged(Verdict::MayBe, false, true), Ok(TheKey::WhenAsked));
        assert_eq!(
            judged(Verdict::TellsNothing, false, true),
            Ok(TheKey::WhenAsked)
        );
        assert_eq!(
            judged(Verdict::TellsNothing, false, false),
            Err(Staying::AsksForAKeyAllOfASudden)
        );
        assert_eq!(
            judged(Verdict::AnotherPrinter, false, true),
            Err(Staying::AnotherPrinter)
        );
    }
}
