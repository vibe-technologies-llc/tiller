use std::{cell::RefCell, future::ready, rc::Rc};

use tiller_client::Uploads;
use web_sys::File;

type HasSent = Rc<dyn Fn(u64)>;
type HasEnded = Rc<dyn Fn(Answered)>;

thread_local! {
    static POSTED: RefCell<Vec<Posted>> = const { RefCell::new(Vec::new()) };
}

#[derive(Clone, Default)]
pub struct Parcel {
    pub name: String,
    pub size: u64,
    pub bytes: Vec<u8>,
}

pub struct Answered {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Answered {
    pub fn outcome(&self) -> Result<(), String> {
        if matches!(self.status, 200 | 201) {
            Ok(())
        } else {
            Err(Uploads::refusal(self.status, &self.body))
        }
    }
}

#[derive(Clone)]
pub struct Posted {
    pub address: String,
    pub fields: Vec<(String, String)>,
    pub name: String,
    pub bytes: Vec<u8>,
    pub has_sent: HasSent,
    pub has_ended: HasEnded,
    pub is_wanted: Rc<RefCell<bool>>,
}

pub struct Posting(Rc<RefCell<bool>>);

impl From<File> for Parcel {
    fn from(file: File) -> Self {
        Self {
            name: file.name(),
            ..Self::default()
        }
    }
}

impl Parcel {
    pub async fn of_pieces(name: &str, pieces: impl Iterator<Item = &[u8]>) -> Option<Self> {
        let bytes = pieces.collect::<Vec<_>>().concat();

        ready(Some(Self {
            name: name.to_owned(),
            size: bytes.len() as u64,
            bytes,
        }))
        .await
    }

    pub fn name(&self) -> String {
        self.name.clone()
    }

    pub fn size(&self) -> u64 {
        self.size
    }
}

impl Posting {
    pub fn send(
        address: &str,
        fields: &[(&str, &str)],
        parcel: &Parcel,
        has_sent: impl Fn(u64) + 'static,
        has_ended: impl Fn(Answered) + 'static,
    ) -> Option<Self> {
        let is_wanted = Rc::new(RefCell::new(true));

        if address.is_empty() {
            return None;
        }

        POSTED.with_borrow_mut(|posted| {
            posted.push(Posted {
                address: address.to_owned(),
                fields: fields
                    .iter()
                    .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                    .collect(),
                name: parcel.name(),
                bytes: parcel.bytes.clone(),
                has_sent: Rc::new(has_sent),
                has_ended: Rc::new(has_ended),
                is_wanted: Rc::clone(&is_wanted),
            });
        });
        Some(Self(is_wanted))
    }

    pub fn all() -> Vec<Posted> {
        POSTED.with_borrow(Clone::clone)
    }
}

impl Drop for Posting {
    fn drop(&mut self) {
        *self.0.borrow_mut() = false;
    }
}
