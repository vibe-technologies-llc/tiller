use std::fmt::{self, Debug, Formatter, Write as _};

use qrcodegen::{QrCode as Encoded, QrCodeEcc};
use tiller_protocol::calls::notices::Subscription;

const QUIET_ZONE: i32 = 4;
const USUAL_SERVER: &str = "https://ntfy.sh";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phone {
    #[default]
    Android,
    Iphone,
}

#[derive(Clone, PartialEq, Eq)]
pub struct QrCode {
    side: i32,
    dark: Vec<bool>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ReceiverCode {
    pub id: String,
    pub warnings: Vec<String>,
    server: String,
    address: String,
    opens_on_android: String,
    opens_on_iphone: String,
    android: Option<QrCode>,
    iphone: Option<QrCode>,
}

impl Phone {
    pub const ALL: [Self; 2] = [Self::Android, Self::Iphone];
    pub const CHOICE: &str = "Phone";

    pub fn name(self) -> &'static str {
        match self {
            Self::Android => "Android",
            Self::Iphone => "iPhone",
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Self::Android => "Scan it with the camera; ntfy opens and asks to subscribe.",

            Self::Iphone => {
                "Scan it with the camera to open the address. In ntfy, press + and enter its last \
                 part as the topic."
            }
        }
    }
}

impl QrCode {
    pub fn example() -> Option<Self> {
        Self::of("https://ntfy.sh/example")
    }

    fn of(text: &str) -> Option<Self> {
        let encoded = Encoded::encode_text(text, QrCodeEcc::Medium).ok()?;
        let side = encoded.size() + 2 * QUIET_ZONE;

        let dark = (0..side)
            .flat_map(|y| (0..side).map(move |x| (x, y)))
            .map(|(x, y)| encoded.get_module(x - QUIET_ZONE, y - QUIET_ZONE))
            .collect();

        Some(Self { side, dark })
    }

    pub fn side(&self) -> u32 {
        self.side.unsigned_abs()
    }

    pub fn dark(&self) -> impl Iterator<Item = (u32, u32)> {
        let side = self.side();

        self.dark
            .iter()
            .zip(0_u32..)
            .filter(|(is_dark, _)| **is_dark)
            .map(move |(_, index)| (index % side, index / side))
    }

    pub fn svg_path(&self) -> String {
        self.dark().fold(String::new(), |mut path, (x, y)| {
            let _a_string_takes_all = write!(path, "M{x} {y}h1v1h-1z");

            path
        })
    }
}

impl ReceiverCode {
    pub const TITLE: &str = "Notices on your phone";
    pub const INSTALL: &str =
        "First install ntfy on your phone, from the App Store, Google Play or F-Droid.";
    pub const ADDRESS: &str = "Address";
    pub const OPEN: &str = "Open the address";
    pub const COPY: &str = "Copy";
    pub const COPIED: &str = "Copied";
    pub const NOT_COPIED: &str = "Copy it by hand";
    pub const PICTURE: &str = "QR code for the address below";
    pub const ONLY_NOW: &str = "This is shown only now and never again. If you miss it, remove \
                                this receiver and set up a new one.";
    pub const CLOSE: &str = "Close";

    pub(super) fn of(id: String, subscription: &Subscription) -> Self {
        Self {
            id,
            warnings: subscription.warnings.clone(),
            server: subscription.server.clone(),
            address: subscription.address.reveal().to_owned(),
            opens_on_android: subscription.qr_code_for_android.reveal().to_owned(),
            opens_on_iphone: subscription.qr_code_for_iphone.reveal().to_owned(),
            android: QrCode::of(subscription.qr_code_for_android.reveal()),
            iphone: QrCode::of(subscription.qr_code_for_iphone.reveal()),
        }
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    pub fn opens_on(&self, phone: Phone) -> &str {
        match phone {
            Phone::Android => &self.opens_on_android,
            Phone::Iphone => &self.opens_on_iphone,
        }
    }

    pub fn own_server(&self) -> Option<String> {
        (self.server != USUAL_SERVER)
            .then(|| format!("The server is {}, not ntfy.sh.", self.server))
    }

    pub fn qr(&self, phone: Phone) -> Option<&QrCode> {
        match phone {
            Phone::Android => self.android.as_ref(),
            Phone::Iphone => self.iphone.as_ref(),
        }
    }
}

impl Debug for QrCode {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("QrCode")
    }
}

impl Debug for ReceiverCode {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ReceiverCode")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}
