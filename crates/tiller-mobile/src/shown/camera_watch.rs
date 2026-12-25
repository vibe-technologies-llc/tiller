#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ShownCameraPicture {
    Jpeg {
        bytes: Vec<u8>,
    },
    Pixels {
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct ShownCameraWatch {
    pub words: String,
    pub trouble: Option<String>,
    pub takes_stills: bool,
    pub shows_picture: bool,
}
