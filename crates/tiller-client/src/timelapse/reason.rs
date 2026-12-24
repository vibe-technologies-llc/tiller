use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimelapseReason {
    NoTimelapse,
    NotReadYet,
    SetInConfiguration,
    NotOnTheScale { least: String, most: String },
    NoPictures,
    BeingMade,
    MadeAfterThePrint,
}

impl fmt::Display for TimelapseReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NoTimelapse => "This server makes no time-lapses",
            Self::NotReadYet => "Still reading the time-lapse",
            Self::SetInConfiguration => "It is set in the server's configuration",
            Self::NoPictures => "There are no pictures yet",
            Self::BeingMade => "The video is being made",
            Self::MadeAfterThePrint => "It is made by itself once the print is over",

            Self::NotOnTheScale { least, most } => {
                return write!(formatter, "From {least} to {most}");
            }
        })
    }
}
