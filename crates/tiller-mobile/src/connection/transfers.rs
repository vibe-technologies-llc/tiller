use std::sync::Arc;

use parking_lot::Mutex;
use tiller_client::{
    Action, Depth, Download, FileDeed, FilePath, Reason, Upload, UploadId, UploadStage, Uploads,
};

use super::{PrinterConnection, core::Core, view::View};
use crate::{
    MobileError, PrinterFormField, PrinterHaul, PrinterTransferId, PrinterTransferTrouble,
    ShownButton, ShownQuestion, ShownTransferRow, ShownTransfers, action::file_path,
};

const DOWNLOADS: &str = "Downloads";
const CALLED_OFF: &str = "Called off";
const UNREADABLE: &str = "The phone could not read the whole file.";
const UNOPENABLE: &str = "The phone could not read the file.";
const UNOPENABLE_AND_UNNAMED: &str = "A file that was given could not be read.";
const UNNAMED: &str = "A file that was given has no name.";
const UNWRITABLE: &str = "The phone could not write the file there.";
const LEFT_BEHIND: &str = "Part of it is left where it was to go.";

#[derive(uniffi::Object)]
pub struct PrinterTransfers {
    core: Arc<Core>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    uploads: Uploads,
    downloads: Vec<(u64, Download)>,
    last_download: u64,
}

#[uniffi::export]
impl PrinterConnection {
    pub fn transfers(&self) -> Arc<PrinterTransfers> {
        Arc::new(PrinterTransfers {
            core: Arc::clone(&self.core),
            state: Mutex::default(),
        })
    }
}

#[uniffi::export]
impl PrinterTransfers {
    pub fn add(
        &self,
        folder: String,
        name: String,
        size: u64,
    ) -> Result<PrinterTransferId, MobileError> {
        let folder = file_path(&folder)?;
        let id = self.state.lock().add(&folder, &name, size);

        Ok(PrinterTransferId::Upload {
            number: id.number(),
        })
    }

    pub fn cannot_be_read(&self, name: String) {
        let words = if name.is_empty() {
            UNOPENABLE_AND_UNNAMED
        } else {
            UNOPENABLE
        };

        self.state
            .lock()
            .uploads
            .add_refused(&FilePath::gcodes(), &name, words.to_owned());
    }

    pub fn stopping(&self) -> Option<ShownQuestion> {
        let state = self.state.lock();

        self.core.look(|view| {
            let under_way: Vec<_> = state
                .shown(view)
                .rows
                .into_iter()
                .filter(|row| row.can_be_called_off)
                .map(|row| row.name)
                .collect();
            let names: Vec<_> = under_way.iter().map(String::as_str).collect();

            Uploads::stopping(&names).map(Into::into)
        })
    }

    pub fn add_to_print(&self, name: String, size: u64) -> PrinterTransferId {
        let folder = FilePath::gcodes();
        let is_printable = folder.join(&name).is_some_and(|path| path.is_a_gcode());
        let mut state = self.state.lock();

        let id = state.add(&folder, &name, size);

        if !is_printable {
            let words = Reason::NotPrintable(name).to_string();

            state.uploads.end(id, Err(words));
        }

        PrinterTransferId::Upload {
            number: id.number(),
        }
    }

    pub fn go_on(&self) -> Option<PrinterHaul> {
        let mut state = self.state.lock();

        let folders = self
            .core
            .look(|view| state.uploads.folders_to_read(view.session));

        for folder in folders {
            self.core.look_into_folder(&folder, Depth::Here);
        }

        let next = self.core.look(|view| {
            state.uploads.check(view.session);
            state.uploads.begin_the_next(view.session, view.now)
        })?;

        Some(self.haul_of(&next))
    }

    pub fn question(&self) -> Option<ShownQuestion> {
        self.state.lock().uploads.question().map(Into::into)
    }

    pub fn answer(&self, is_agreed: bool) {
        self.state.lock().uploads.answer(is_agreed);
    }

    pub fn download(&self, file: String) -> Result<PrinterHaul, MobileError> {
        let path = file_path(&file)?;
        let (size, now) = self.core.look(|view| {
            let size = view
                .session
                .files()
                .item(&path)
                .and_then(|item| item.size)
                .unwrap_or_default();

            (size, view.now)
        });
        let mut state = self.state.lock();

        state.last_download += 1;

        let number = state.last_download;

        state
            .downloads
            .push((number, Download::new(path.name(), size, now)));

        let (address, _) = self.core.is_answering_at();

        Ok(PrinterHaul {
            id: PrinterTransferId::Download { number },
            address: address.url_of(&path.served_at()),
            name: path.name().to_owned(),
            fields: Vec::new(),
        })
    }

    pub fn has_moved(&self, id: PrinterTransferId, bytes: u64) {
        let mut state = self.state.lock();

        match id {
            PrinterTransferId::Upload { number } => {
                if let Some(id) = state.upload(number) {
                    state.uploads.has_sent(id, bytes);
                }
            }

            PrinterTransferId::Download { number } => {
                if let Some(download) = state.download(number) {
                    download.has_moved(bytes);
                }
            }
        }
    }

    pub fn answered(
        &self,
        id: PrinterTransferId,
        status: u16,
        body: Vec<u8>,
        is_left_behind: bool,
    ) {
        let outcome = if (200..300).contains(&status) {
            Ok(())
        } else {
            Err(said_with(Uploads::refusal(status, &body), is_left_behind))
        };

        self.state.lock().end(id, outcome);
    }

    pub fn gave_up(
        &self,
        id: PrinterTransferId,
        trouble: PrinterTransferTrouble,
        is_left_behind: bool,
    ) {
        let words = match trouble {
            PrinterTransferTrouble::Lost => Uploads::LOST.to_owned(),
            PrinterTransferTrouble::Unreadable => UNREADABLE.to_owned(),
            PrinterTransferTrouble::Unwritable => UNWRITABLE.to_owned(),
        };

        self.state
            .lock()
            .end(id, Err(said_with(words, is_left_behind)));
    }

    pub fn call_off(&self, id: PrinterTransferId) {
        let mut state = self.state.lock();

        match id {
            PrinterTransferId::Upload { number } => {
                if let Some(id) = state.upload(number) {
                    state.uploads.call_off(id);
                }
            }

            PrinterTransferId::Download { number } => {
                if let Some(download) = state.download(number)
                    && !download.is_over()
                {
                    download.end(Err(CALLED_OFF.to_owned()));
                }
            }
        }
    }

    pub fn left_behind(&self, id: PrinterTransferId) {
        if let PrinterTransferId::Download { number } = id
            && let Some(download) = self.state.lock().download(number)
        {
            download.end(Err(format!("{CALLED_OFF}. {LEFT_BEHIND}")));
        }
    }

    pub fn put_away(&self) {
        let mut state = self.state.lock();

        state.uploads.put_away();
        state.downloads.retain(|(_, download)| !download.is_over());
    }

    pub fn shown(&self) -> ShownTransfers {
        let state = self.state.lock();

        self.core.look(|view| state.shown(view))
    }
}

fn said_with(words: String, is_left_behind: bool) -> String {
    if is_left_behind {
        format!("{words} {LEFT_BEHIND}")
    } else {
        words
    }
}

impl PrinterTransfers {
    fn haul_of(&self, upload: &Upload) -> PrinterHaul {
        let (address, _) = self.core.is_answering_at();

        PrinterHaul {
            id: PrinterTransferId::Upload {
                number: upload.id.number(),
            },
            address: address.url_of(Upload::SENT_TO),
            name: upload.name.clone(),
            fields: upload
                .fields()
                .into_iter()
                .map(|(name, value)| PrinterFormField {
                    name: name.to_owned(),
                    value,
                })
                .collect(),
        }
    }
}

impl State {
    fn add(&mut self, folder: &FilePath, name: &str, size: u64) -> UploadId {
        if name.is_empty() {
            return self.uploads.add_refused(folder, name, UNNAMED.to_owned());
        }

        self.uploads.add(folder, name, size)
    }

    fn upload(&self, number: u64) -> Option<UploadId> {
        self.uploads.numbered(number).map(|upload| upload.id)
    }

    fn download(&mut self, number: u64) -> Option<&mut Download> {
        self.downloads
            .iter_mut()
            .find(|(known, _)| *known == number)
            .map(|(_, download)| download)
    }

    fn end(&mut self, id: PrinterTransferId, outcome: Result<(), String>) {
        match id {
            PrinterTransferId::Upload { number } => {
                if let Some(id) = self.upload(number) {
                    self.uploads.end(id, outcome);
                }
            }

            PrinterTransferId::Download { number } => {
                if let Some(download) = self.download(number)
                    && !download.is_over()
                {
                    download.end(outcome);
                }
            }
        }
    }

    fn shown(&self, view: &View) -> ShownTransfers {
        let uploads = self.uploads.shown(view.now).into_iter().map(|upload| {
            let number = upload.id.number();

            ShownTransferRow {
                id: PrinterTransferId::Upload { number },
                print: self.print_of(view, number),
                name: upload.transfer.name,
                words: upload.transfer.words,
                fraction: upload.transfer.fraction,
                tone: upload.transfer.tone.into(),
                can_be_called_off: upload.transfer.can_be_called_off,
            }
        });
        let downloads = self.downloads.iter().map(|(number, download)| {
            let transfer = download.shown(view.now);

            ShownTransferRow {
                id: PrinterTransferId::Download { number: *number },
                name: transfer.name,
                words: transfer.words,
                fraction: transfer.fraction,
                tone: transfer.tone.into(),
                can_be_called_off: transfer.can_be_called_off,
                print: None,
            }
        });
        let words = if self.uploads.is_empty() {
            DOWNLOADS.to_owned()
        } else {
            self.uploads.words()
        };
        let is_busy =
            self.uploads.is_busy() || self.downloads.iter().any(|(_, one)| !one.is_over());

        ShownTransfers {
            words,
            is_busy,
            rows: uploads.chain(downloads).collect(),
        }
    }

    fn print_of(&self, view: &View, number: u64) -> Option<ShownButton> {
        let upload = self.uploads.numbered(number)?;

        if upload.stage != UploadStage::Done {
            return None;
        }

        let path = upload.becomes().filter(FilePath::is_a_gcode)?;
        let action: Option<Action> = FileDeed::Print.action(view.session, &[path]);

        action.map(|action| view.button(action))
    }
}
