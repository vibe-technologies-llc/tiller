use crate::{Likeness, readable::readable};

const LONGEST_NAME: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stranger {
    pub seen: Likeness,
    pub was_shown_the_key: bool,
    pub proof_failed: bool,
}

impl Stranger {
    pub const IT_IS_THE_SAME: &str = "It is the same printer";
    pub const LOOK_FOR_IT: &str = "Look for it on the network";

    pub fn headline(name: &str) -> String {
        format!("This does not look like {name}")
    }

    pub fn words(&self, name: &str, address: &str) -> String {
        if self.proof_failed {
            let change = if self.seen.public_key.is_some() {
                "has a different signing key"
            } else {
                "could not prove it has the signing key"
            };

            return format!(
                "The device at {address} {change} for {name}. It was shown no API key or login. \
                 If you reinstalled tillerd or went back to Moonraker, check the address before you accept it."
            );
        }

        let itself = self
            .seen
            .hostname
            .as_deref()
            .map(|hostname| readable(hostname, LONGEST_NAME))
            .filter(|hostname| !hostname.is_empty())
            .map_or_default(|hostname| format!(" and calls itself “{hostname}”"));

        let what_it_got = if self.was_shown_the_key {
            format!(
                "It asked for the key before it said who it is, and was shown it: if the device \
                 is not yours, give {name} a new key."
            )
        } else {
            "It was shown no key and is sent nothing.".to_owned()
        };

        format!(
            "Another device answers at {address}{itself}. The router may have given it the \
             address of {name}. {what_it_got} If {name} only got another network card or another \
             name, say so here."
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stranger(hostname: Option<&str>, was_shown_the_key: bool) -> Stranger {
        Stranger {
            seen: Likeness {
                hostname: hostname.map(str::to_owned),
                ..Likeness::default()
            },
            was_shown_the_key,
            proof_failed: false,
        }
    }

    #[test]
    fn a_stranger_is_named_by_what_can_be_read_of_its_own_name() {
        let words = stranger(Some("en\u{202e}der\n"), false).words("Voron", "192.168.1.40:7125");

        assert!(words.contains("calls itself “ender”"), "{words}");
        assert!(words.contains("was shown no key"), "{words}");
        assert!(
            !stranger(None, false)
                .words("Voron", "x")
                .contains("calls itself")
        );
    }

    #[test]
    fn whoever_was_shown_the_key_is_not_said_to_have_got_nothing() {
        let words = stranger(None, true).words("Voron", "192.168.1.40:7125");

        assert!(words.contains("give Voron a new key"), "{words}");
        assert!(!words.contains("no key"), "{words}");
    }
}
