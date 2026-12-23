#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum Place {
    #[default]
    Home,
    Away,
}

impl Place {
    pub const TAKE_IT: &str = "Use it too";
    pub const DECLINE_IT: &str = "No, thanks";
    pub const A_PAGE_FROM_AWAY: &str = "This page comes through Cloudflare. What you press and \
                                        see takes a moment longer, pictures and uploads take a \
                                        good deal longer, and an upload may have 100 MB at most. \
                                        A page cannot change over by itself: at home, open the \
                                        printer's own address.";

    pub fn offer(self, address: &str) -> String {
        match self {
            Self::Home => format!(
                "At home this printer also answers at {address}, straight and without Cloudflare \
                 in between."
            ),

            Self::Away => format!(
                "This printer can also be reached from outside, at {address}. tiller goes there \
                 only when it does not answer at home."
            ),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Home => "At home",
            Self::Away => "Away",
        }
    }

    pub fn sentence(self) -> &'static str {
        match self {
            Self::Home => "Connected straight to the printer. Nothing goes through Cloudflare.",

            Self::Away => {
                "Connected through Cloudflare. What you press and see takes a moment longer, \
                 pictures and uploads take a good deal longer, and an upload may have 100 MB at \
                 most. At home tiller goes back to the printer's own address by itself."
            }
        }
    }
}
