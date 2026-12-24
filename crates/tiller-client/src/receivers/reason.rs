use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReceiverReason {
    NotServed,
    NotReadYet,
    NotThere,
    TestUnderWay,
}

impl fmt::Display for ReceiverReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotServed => "This server sends no notices",
            Self::NotReadYet => "The receivers are not read yet",
            Self::NotThere => "That receiver is not there anymore",
            Self::TestUnderWay => "A test is under way",
        })
    }
}
