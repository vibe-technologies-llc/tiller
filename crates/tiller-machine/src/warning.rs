use std::fmt::{self, Display, Formatter};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostWarning {
    NoServiceManager,
    PowerNotPermitted,
    InsideContainer(String),
    ThrottlingNotTold,
}

impl Display for HostWarning {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoServiceManager => formatter.write_str(
                "The system's D-Bus cannot be reached: services cannot be managed, and this \
                 computer cannot be shut down or restarted from here.",
            ),
            Self::PowerNotPermitted => formatter.write_str(
                "This computer cannot be shut down or restarted from here: polkit does not let \
                 tillerd do it. Is /usr/share/polkit-1/rules.d/tillerd.rules there, and was \
                 tillerd started as the service tillerd@<user>?",
            ),
            Self::InsideContainer(container) => write!(
                formatter,
                "tillerd runs inside a {container} container: the computer around it cannot be \
                 shut down or restarted from here."
            ),
            Self::ThrottlingNotTold => formatter.write_str(
                "This Raspberry Pi does not say whether it is throttled: neither its firmware's \
                 get_throttled nor /usr/bin/vcgencmd can be read.",
            ),
        }
    }
}
