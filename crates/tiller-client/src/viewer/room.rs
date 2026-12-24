#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewerRoom {
    #[default]
    Computer,
    Browser,
    Phone,
}

const MEBIBYTE: usize = 1024 * 1024;

impl ViewerRoom {
    pub(super) fn for_toolpaths(self) -> usize {
        MEBIBYTE
            * match self {
                Self::Computer => 192,
                Self::Browser => 64,
                Self::Phone => 24,
            }
    }

    pub(super) fn for_the_layers_below(self) -> usize {
        match self {
            Self::Computer => MEBIBYTE,
            Self::Browser => MEBIBYTE / 4,
            Self::Phone => MEBIBYTE / 8,
        }
    }

    pub fn most_pixels_for_one(self) -> f64 {
        match self {
            Self::Computer => 3.0,
            Self::Browser | Self::Phone => 2.0,
        }
    }

    pub(super) fn keeps(self) -> &'static str {
        match self {
            Self::Computer => "This app keeps 200 MB of toolpaths",
            Self::Browser => "A browser keeps 67 MB of toolpaths",
            Self::Phone => "A phone or tablet keeps 25 MB of toolpaths, less than a computer",
        }
    }
}
