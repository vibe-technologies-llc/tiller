use std::{
    fs::File,
    io::{self, Read as _},
    path::{Path, PathBuf},
};

use crate::{MachineError, tree::Tree};

const LARGEST: u64 = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeasuredFile {
    pub folder: &'static str,
    pub names_a_device_in: &'static str,
    pub device: String,
    pub file: String,
}

impl MeasuredFile {
    pub(crate) fn read(&self, tree: &Tree) -> Result<String, MachineError> {
        let folder = Path::new(self.folder.trim_start_matches('/'));
        let device = self.find_the_device(tree, folder)?;

        read_a_little(&tree.path(folder.join(&device).join(&self.file))).map_err(|source| {
            MachineError::NotMeasured {
                path: Path::new(self.folder).join(device).join(&self.file),
                source,
            }
        })
    }

    fn find_the_device(&self, tree: &Tree, folder: &Path) -> Result<PathBuf, MachineError> {
        if tree.has(folder.join(&self.device)) {
            return Ok(PathBuf::from(&self.device));
        }

        let is_named_so = |entry: &String| {
            tree.line(folder.join(entry).join(self.names_a_device_in))
                .is_some_and(|name| name == self.device)
        };
        let mut named_so = tree.names(folder).into_iter().filter(is_named_so);

        match (named_so.next(), named_so.next()) {
            (Some(only), None) => Ok(PathBuf::from(only)),

            (Some(_), Some(_)) => Err(MachineError::SeveralNamedSo {
                folder: self.folder,
                device: self.device.clone(),
            }),

            (None, _) => Err(MachineError::NothingNamedSo {
                folder: self.folder,
                device: self.device.clone(),
            }),
        }
    }
}

fn read_a_little(path: &Path) -> io::Result<String> {
    let mut text = String::new();

    File::open(path)?.take(LARGEST).read_to_string(&mut text)?;

    Ok(text)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;

    fn measured(device: &str, file: &str) -> MeasuredFile {
        MeasuredFile {
            folder: "/sys/class/hwmon",
            names_a_device_in: "name",
            device: device.to_owned(),
            file: file.to_owned(),
        }
    }

    fn with(files: &[(&str, &str)]) -> (TempDir, Tree) {
        let root = tempfile::tempdir().unwrap();

        for (path, text) in files {
            let path = root.path().join("sys/class/hwmon").join(path);

            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        let tree = Tree::at(root.path());

        (root, tree)
    }

    #[test]
    fn a_device_is_found_by_its_folder_and_by_the_name_it_gives_itself() {
        let (_root, tree) = with(&[
            ("hwmon0/name", "nvme\n"),
            ("hwmon3/name", "sht3x\n"),
            ("hwmon3/temp1_input", "21500\n"),
        ]);

        for device in ["hwmon3", "sht3x"] {
            assert_eq!(
                measured(device, "temp1_input").read(&tree).unwrap(),
                "21500\n"
            );
        }
    }

    #[test]
    fn what_cannot_be_measured_is_told_apart() {
        let (_root, tree) = with(&[
            ("hwmon0/name", "nvme\n"),
            ("hwmon1/name", "nvme\n"),
            ("hwmon2/name", "sht3x\n"),
        ]);

        assert!(matches!(
            measured("nvme", "temp1_input").read(&tree),
            Err(MachineError::SeveralNamedSo { .. })
        ));
        assert!(matches!(
            measured("bme280", "temp1_input").read(&tree),
            Err(MachineError::NothingNamedSo { .. })
        ));
        assert!(matches!(
            measured("sht3x", "temp1_input").read(&tree),
            Err(MachineError::NotMeasured { path, .. })
                if path == Path::new("/sys/class/hwmon/hwmon2/temp1_input")
        ));
    }

    #[test]
    fn a_file_without_an_end_is_read_no_further_than_a_measurement_goes() {
        let (_root, tree) = with(&[("hwmon0/temp1_input", &"1".repeat(10_000))]);

        let read = measured("hwmon0", "temp1_input").read(&tree).unwrap();

        assert_eq!(u64::try_from(read.len()).unwrap(), LARGEST);
    }
}
