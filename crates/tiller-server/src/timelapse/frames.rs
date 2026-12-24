use bytes::Bytes;
use tiller_camera::whole_picture;
use tiller_files::{Address, Files, FilesError, RelativePath};

pub const ROOT: &str = "timelapse_frames";

const BEGINNING: &str = "frame";
const EXTENSION: &str = ".jpg";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Frames {
    pub numbers: Vec<u32>,
    pub bytes: u64,
}

pub fn path_of(recording: u64, frame: u32) -> String {
    format!("{recording}/{BEGINNING}{frame:06}{EXTENSION}")
}

pub fn address_of(recording: u64, frame: u32) -> Result<Address, FilesError> {
    Ok(Address::new(
        ROOT,
        RelativePath::parse(&path_of(recording, frame))?,
    ))
}

pub fn folder_of(recording: u64) -> Result<Address, FilesError> {
    Ok(Address::new(
        ROOT,
        RelativePath::parse(&recording.to_string())?,
    ))
}

pub fn of(files: &Files, recording: u64) -> Result<Frames, FilesError> {
    let listing = match files.list_folder(&folder_of(recording)?) {
        Err(FilesError::FolderMissing(_)) => return Ok(Frames::default()),
        listing => listing?,
    };

    let mut frames = Frames::default();

    for file in listing.files {
        if let Some(number) = number_in(&file.name) {
            frames.numbers.push(number);
            frames.bytes += file.info.size;
        }
    }

    frames.numbers.sort_unstable();

    Ok(frames)
}

pub fn read(files: &Files, recording: u64, frame: u32) -> Result<Option<Bytes>, FilesError> {
    let address = address_of(recording, frame)?;
    let file = files.open_file(&address)?;
    let length = usize::try_from(file.size()).unwrap_or(usize::MAX);

    let read = file.read_at(0, length).ok();

    Ok(read.map(Bytes::from).and_then(whole_picture))
}

pub fn sweep_all_but(files: &Files, recordings: &[u64]) -> Result<usize, FilesError> {
    let everything = Address::new(ROOT, RelativePath::default());

    let mut swept = files.sweep_folder(&everything, |name| {
        name.parse::<u64>()
            .is_ok_and(|recording| !recordings.contains(&recording))
    })?;

    for recording in recordings {
        swept += files.sweep_folder(&folder_of(*recording)?, |_| false)?;
    }

    Ok(swept)
}

fn number_in(name: &str) -> Option<u32> {
    name.strip_prefix(BEGINNING)?
        .strip_suffix(EXTENSION)?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_named_as_by_the_plugin_and_found_again_by_its_number() {
        assert_eq!(path_of(3, 12), "3/frame000012.jpg");
        assert_eq!(number_in("frame000012.jpg"), Some(12));
        assert_eq!(number_in("frame1000000.jpg"), Some(1_000_000));

        for other in ["notes.txt", "frame.jpg", "frame12.png"] {
            assert_eq!(number_in(other), None);
        }
    }
}
