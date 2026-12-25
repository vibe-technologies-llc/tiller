use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum NumberError {
    #[error("Invalid value for '{field}': {value} is not from {lowest} to {highest}")]
    OutOfRange {
        field: &'static str,
        value: i64,
        lowest: u32,
        highest: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Range {
    pub lowest: u32,
    pub highest: u32,
    pub default: u32,
}

impl Range {
    fn holding(self, field: &'static str, value: i64) -> Result<u32, NumberError> {
        u32::try_from(value)
            .ok()
            .filter(|value| (self.lowest..=self.highest).contains(value))
            .ok_or(NumberError::OutOfRange {
                field,
                value,
                lowest: self.lowest,
                highest: self.highest,
            })
    }
}

macro_rules! numbers {
    ($($name:ident: $field:literal, $lowest:literal to $highest:literal, usually $default:literal;)*) => {
        $(
            #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
            #[serde(try_from = "i64", into = "u32")]
            pub struct $name(u32);

            impl $name {
                pub const RANGE: Range = Range {
                    lowest: $lowest,
                    highest: $highest,
                    default: $default,
                };

                pub const fn get(self) -> u32 {
                    self.0
                }

                pub const fn nearest(value: u32) -> Self {
                    if value < $lowest {
                        Self($lowest)
                    } else if value > $highest {
                        Self($highest)
                    } else {
                        Self(value)
                    }
                }
            }

            impl Default for $name {
                fn default() -> Self {
                    Self($default)
                }
            }

            impl TryFrom<i64> for $name {
                type Error = NumberError;

                fn try_from(value: i64) -> Result<Self, Self::Error> {
                    Self::RANGE.holding($field, value).map(Self)
                }
            }

            impl From<$name> for u32 {
                fn from(number: $name) -> Self {
                    number.0
                }
            }
        )*
    };
}

numbers! {
    FrameRate: "frame_rate", 1 to 120, usually 15;
    PictureQuality: "picture_quality", 1 to 100, usually 80;
    VideoQuality: "quality", 1 to 100, usually 60;
    Bitrate: "bitrate", 100 to 20000, usually 2000;
    KeyframeDistance: "keyframe_every", 1 to 10, usually 2;
    Threads: "threads", 1 to 16, usually 1;
}

const SMALLEST_SIDE: u32 = 16;
const LONGEST_WIDTH: u32 = 3840;
const LONGEST_HEIGHT: u32 = 2160;
const USUAL_SIZES: [(u32, u32); 5] = [
    (640, 480),
    (854, 480),
    (1280, 720),
    (1920, 1080),
    (3840, 2160),
];

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "WrittenSize")]
pub struct FrameSize {
    width: u32,
    height: u32,
}

#[derive(Deserialize)]
struct WrittenSize {
    width: i64,
    height: i64,
}

impl FrameSize {
    pub fn new(width: u32, height: u32) -> Result<Self, NumberError> {
        WrittenSize {
            width: width.into(),
            height: height.into(),
        }
        .try_into()
    }

    pub fn usual() -> impl Iterator<Item = Self> {
        USUAL_SIZES
            .into_iter()
            .map(|(width, height)| Self { width, height })
    }

    pub fn width(self) -> u32 {
        self.width
    }

    pub fn height(self) -> u32 {
        self.height
    }

    pub fn area(self) -> u32 {
        self.width * self.height
    }

    pub fn aspect_ratio(self) -> (u32, u32) {
        let shared = greatest_shared_divisor(self.width, self.height);

        (self.width / shared, self.height / shared)
    }

    #[must_use]
    pub fn within(self, largest: Self) -> Self {
        if self.width <= largest.width && self.height <= largest.height {
            return self;
        }

        let is_wider = self.width * largest.height > largest.width * self.height;
        let (width, height) = if is_wider {
            (largest.width, self.height * largest.width / self.width)
        } else {
            (self.width * largest.height / self.height, largest.height)
        };
        let even = |side: u32| (side & !1).max(SMALLEST_SIDE);

        Self {
            width: even(width),
            height: even(height),
        }
    }
}

impl TryFrom<WrittenSize> for FrameSize {
    type Error = NumberError;

    fn try_from(written: WrittenSize) -> Result<Self, Self::Error> {
        let side = |highest| Range {
            lowest: SMALLEST_SIDE,
            highest,
            default: highest,
        };

        Ok(Self {
            width: side(LONGEST_WIDTH).holding("width", written.width)?,
            height: side(LONGEST_HEIGHT).holding("height", written.height)?,
        })
    }
}

fn greatest_shared_divisor(one: u32, other: u32) -> u32 {
    if other == 0 {
        one
    } else {
        greatest_shared_divisor(other, one % other)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn size(width: u32, height: u32) -> FrameSize {
        FrameSize::new(width, height).unwrap()
    }

    #[test]
    fn a_number_out_of_its_range_is_refused_by_name() {
        let refused = serde_json::from_value::<FrameRate>(json!(121)).unwrap_err();

        assert_eq!(
            refused.to_string(),
            "Invalid value for 'frame_rate': 121 is not from 1 to 120"
        );
        assert!(serde_json::from_value::<PictureQuality>(json!(-1)).is_err());
        assert!(serde_json::from_value::<FrameSize>(json!({"width": 99999, "height": 9})).is_err());
        assert_eq!(
            serde_json::to_value(FrameRate::default()).unwrap(),
            json!(15)
        );
    }

    #[test]
    fn a_size_is_made_smaller_without_being_stretched() {
        let (small, wide) = (size(854, 480), size(1280, 720));

        assert_eq!(size(1920, 1080).within(small), size(852, 480));
        assert_eq!(size(640, 480).within(small), size(640, 480));
        assert_eq!(size(1600, 1200).within(wide), size(960, 720));
        assert_eq!(size(3840, 1000).within(wide), size(1280, 332));
        assert_eq!(size(1920, 1080).aspect_ratio(), (16, 9));
    }
}
