use std::{
    env,
    fs::{self, File},
    io::{self, Read as _, Write as _},
    os::fd::OwnedFd,
    path::{Path, PathBuf},
};

use rustix::{
    fs::{
        AtFlags, FileType, Mode, OFlags, RenameFlags, fstat, fsync, open, openat, renameat,
        renameat_with, unlinkat,
    },
    io::Errno,
};

use super::{ARGUMENT, Standing};
use crate::{error::DesktopError, folders::autostart_folder};

const FILE_NAME: &str = "tiller.desktop";
const OUR_MARK: &str = "X-Tiller-Autostart";
const DELETED_SUFFIX: &str = " (deleted)";
const LARGEST_ENTRY: u64 = 64 * 1024;
const RESERVED: &str = " \t\n\"'\\><~|&;$*?()#`";

#[derive(Clone, Debug)]
pub struct Autostart {
    folder: Option<PathBuf>,
    program: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Entry {
    Missing,
    OursEnabled,
    OursDisabled,
    Foreign,
}

impl Autostart {
    pub fn of_this_system() -> Self {
        Self {
            folder: autostart_folder().filter(|_| !cfg!(test)),
            program: None,
        }
    }

    #[cfg(test)]
    pub fn in_test_folder(folder: Option<&Path>) -> Self {
        Self {
            folder: folder.map(|folder| folder.join("autostart")),
            program: None,
        }
    }

    #[cfg(test)]
    pub fn in_folder(folder: PathBuf, program: PathBuf) -> Self {
        Self {
            folder: Some(folder),
            program: Some(program),
        }
    }

    #[allow(clippy::unused_self)]
    pub const fn is_offered(&self) -> bool {
        true
    }

    pub fn read(&self) -> Result<Standing, DesktopError> {
        let folder = self
            .folder
            .as_deref()
            .ok_or(DesktopError::NoAutostartFolder)?;
        let path = folder.join(FILE_NAME);

        let dir = match open(
            folder,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        ) {
            Ok(dir) => dir,
            Err(Errno::NOENT) => return Ok(Standing::Off),

            Err(error) => {
                return Err(DesktopError::AutostartUnreadable {
                    path,
                    source: io::Error::from(error),
                });
            }
        };

        Ok(match inspect_in_dir(&dir, &path)? {
            Entry::Missing | Entry::OursDisabled => Standing::Off,
            Entry::OursEnabled => Standing::On,
            Entry::Foreign => Standing::Foreign,
        })
    }

    pub fn set(&self, is_on: bool) -> Result<Standing, DesktopError> {
        if is_on { self.enable() } else { self.disable() }
    }

    fn enable(&self) -> Result<Standing, DesktopError> {
        let folder = self
            .folder
            .as_deref()
            .ok_or(DesktopError::NoAutostartFolder)?;
        let path = folder.join(FILE_NAME);
        let program = match &self.program {
            Some(program) => program.clone(),
            None => env::current_exe().map_err(DesktopError::NoProgramPath)?,
        };
        let content = entry_text(&program)?;

        fs::create_dir_all(folder).map_err(|source| DesktopError::AutostartNotWritten {
            path: path.clone(),
            source,
        })?;

        let dir = open(
            folder,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|error| DesktopError::AutostartNotWritten {
            path: path.clone(),
            source: io::Error::from(error),
        })?;

        let existing = inspect_in_dir(&dir, &path)?;

        if existing == Entry::Foreign {
            return Err(DesktopError::AutostartIsForeign { path });
        }

        write_atomically(&dir, &path, &content, existing == Entry::Missing)?;
        Ok(Standing::On)
    }

    fn disable(&self) -> Result<Standing, DesktopError> {
        let folder = self
            .folder
            .as_deref()
            .ok_or(DesktopError::NoAutostartFolder)?;
        let path = folder.join(FILE_NAME);

        let dir = match open(
            folder,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        ) {
            Ok(dir) => dir,
            Err(Errno::NOENT) => return Ok(Standing::Off),

            Err(error) => {
                return Err(DesktopError::AutostartNotRemoved {
                    path,
                    source: io::Error::from(error),
                });
            }
        };

        match inspect_in_dir(&dir, &path)? {
            Entry::Missing => return Ok(Standing::Off),
            Entry::Foreign => return Err(DesktopError::AutostartIsForeign { path }),
            Entry::OursEnabled | Entry::OursDisabled => {}
        }

        match unlinkat(&dir, FILE_NAME, AtFlags::empty()) {
            Ok(()) | Err(Errno::NOENT) => Ok(Standing::Off),

            Err(error) => Err(DesktopError::AutostartNotRemoved {
                path,
                source: io::Error::from(error),
            }),
        }
    }
}

fn inspect_in_dir(dir: &OwnedFd, path: &Path) -> Result<Entry, DesktopError> {
    let opened = openat(
        dir,
        FILE_NAME,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    );
    let file = match opened {
        Ok(fd) => fd,
        Err(Errno::NOENT) => return Ok(Entry::Missing),
        Err(Errno::LOOP) => return Ok(Entry::Foreign),

        Err(error) => {
            return Err(DesktopError::AutostartUnreadable {
                path: path.to_owned(),
                source: io::Error::from(error),
            });
        }
    };
    let about = fstat(&file).map_err(|error| DesktopError::AutostartUnreadable {
        path: path.to_owned(),
        source: io::Error::from(error),
    })?;

    if FileType::from_raw_mode(about.st_mode) != FileType::RegularFile {
        return Ok(Entry::Foreign);
    }

    let mut bytes = Vec::new();
    let mut reader = File::from(file).take(LARGEST_ENTRY + 1);

    reader
        .read_to_end(&mut bytes)
        .map_err(|source| DesktopError::AutostartUnreadable {
            path: path.to_owned(),
            source,
        })?;

    if bytes.len() as u64 > LARGEST_ENTRY {
        return Ok(Entry::Foreign);
    }

    let Ok(text) = String::from_utf8(bytes) else {
        return Ok(Entry::Foreign);
    };

    Ok(parse_entry(&text))
}

fn write_atomically(
    dir: &OwnedFd,
    path: &Path,
    content: &str,
    must_be_new: bool,
) -> Result<(), DesktopError> {
    let mut random = [0u8; 8];

    getrandom::fill(&mut random)?;

    let temp_name = format!(".{FILE_NAME}.{:016x}.tmp", u64::from_ne_bytes(random));
    let mode = Mode::RUSR | Mode::WUSR | Mode::RGRP | Mode::ROTH;
    let failed = |source| DesktopError::AutostartNotWritten {
        path: path.to_owned(),
        source,
    };

    let fd = openat(
        dir,
        &temp_name,
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        mode,
    )
    .map_err(|error| failed(io::Error::from(error)))?;

    let mut file = File::from(fd);

    if let Err(source) = file
        .write_all(content.as_bytes())
        .and_then(|()| file.sync_all())
    {
        let _may_already_be_gone = unlinkat(dir, &temp_name, AtFlags::empty());

        return Err(failed(source));
    }

    drop(file);

    let renamed = if must_be_new {
        match renameat_with(dir, &temp_name, dir, FILE_NAME, RenameFlags::NOREPLACE) {
            Err(Errno::INVAL | Errno::NOSYS) => renameat(dir, &temp_name, dir, FILE_NAME),
            other => other,
        }
    } else {
        renameat(dir, &temp_name, dir, FILE_NAME)
    };

    if let Err(error) = renamed {
        let _may_already_be_gone = unlinkat(dir, &temp_name, AtFlags::empty());

        if error == Errno::EXIST {
            return Err(DesktopError::AutostartIsForeign {
                path: path.to_owned(),
            });
        }

        return Err(failed(io::Error::from(error)));
    }

    let _some_filesystems_refuse_directory_sync = fsync(dir);
    Ok(())
}

fn entry_text(program: &Path) -> Result<String, DesktopError> {
    let exec = format_exec(program)?;

    Ok(format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=tiller\n\
         Comment=Controls Klipper printers\n\
         Exec={exec}\n\
         Icon=tiller\n\
         Terminal=false\n\
         StartupWMClass=tiller\n\
         X-GNOME-UsesNotifications=true\n\
         {OUR_MARK}=true\n"
    ))
}

fn format_exec(program: &Path) -> Result<String, DesktopError> {
    let cleaned = strip_deleted(program);
    let text = cleaned.to_str().ok_or(DesktopError::ProgramPathNotUtf8)?;

    if text.is_empty() || !cleaned.is_absolute() {
        return Err(DesktopError::ProgramPathNotAbsolute { path: cleaned });
    }

    if text.chars().any(char::is_control) {
        return Err(DesktopError::ProgramPathHasControlCharacters);
    }

    let needs_quotes = text.chars().any(|letter| RESERVED.contains(letter));
    let mut quoted = String::with_capacity(text.len() + 2);

    if needs_quotes {
        quoted.push('"');

        for letter in text.chars() {
            match letter {
                '\\' => quoted.push_str(r"\\\\"),
                '"' => quoted.push_str(r#"\\""#),
                '$' => quoted.push_str(r"\\$"),
                '`' => quoted.push_str(r"\\`"),
                '%' => quoted.push_str("%%"),
                other => quoted.push(other),
            }
        }

        quoted.push('"');
    } else {
        for letter in text.chars() {
            if letter == '%' {
                quoted.push_str("%%");
            } else {
                quoted.push(letter);
            }
        }
    }

    Ok(format!("{quoted} {ARGUMENT}"))
}

fn strip_deleted(path: &Path) -> PathBuf {
    let Some(text) = path.to_str() else {
        return path.to_owned();
    };

    match text.strip_suffix(DELETED_SUFFIX) {
        Some(usual) if !usual.is_empty() && !path.exists() => PathBuf::from(usual),
        _ => path.to_owned(),
    }
}

fn parse_entry(text: &str) -> Entry {
    let mut in_main = false;
    let mut is_ours = false;
    let mut is_hidden = false;
    let mut gnome_disabled = false;

    for line in text.lines() {
        let line = line.trim();

        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        if let Some(group) = line
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            in_main = group == "Desktop Entry";
            continue;
        }

        if !in_main {
            continue;
        }

        let Some((key, value)) = line.split_once('=') else {
            continue;
        };

        match (key.trim(), value.trim()) {
            (OUR_MARK, "true") => is_ours = true,
            ("Hidden", value) => is_hidden = value == "true",
            ("X-GNOME-Autostart-enabled", value) => gnome_disabled = value == "false",
            _ => {}
        }
    }

    if !is_ours {
        Entry::Foreign
    } else if is_hidden || gnome_disabled {
        Entry::OursDisabled
    } else {
        Entry::OursEnabled
    }
}

#[cfg(test)]
mod tests {
    use std::{
        ffi::OsString,
        os::unix::{ffi::OsStringExt as _, fs::symlink},
    };

    use tempfile::TempDir;

    use super::*;

    fn autostart_in(folder: &TempDir, program: &str) -> Autostart {
        Autostart::in_folder(folder.path().join("autostart"), PathBuf::from(program))
    }

    #[test]
    fn tests_never_touch_the_owners_autostart_folder() {
        assert!(matches!(
            Autostart::of_this_system().read(),
            Err(DesktopError::NoAutostartFolder)
        ));
    }

    #[test]
    fn writing_reading_back_and_removing_follows_the_file_itself() {
        let folder = tempfile::tempdir().unwrap();
        let autostart = autostart_in(&folder, "/usr/bin/tiller");
        let file = folder.path().join("autostart").join(FILE_NAME);

        assert_eq!(autostart.read().unwrap(), Standing::Off);
        assert!(!file.exists());

        assert_eq!(autostart.set(true).unwrap(), Standing::On);
        assert_eq!(autostart.read().unwrap(), Standing::On);

        let written = fs::read_to_string(&file).unwrap();

        assert!(written.contains("Exec=/usr/bin/tiller --in-the-tray\n"));
        assert!(written.contains("X-Tiller-Autostart=true\n"));

        assert_eq!(autostart.set(false).unwrap(), Standing::Off);
        assert_eq!(autostart.read().unwrap(), Standing::Off);
        assert!(!file.exists());
    }

    #[test]
    fn awkward_paths_are_quoted_per_the_desktop_entry_specification() {
        assert_eq!(
            format_exec(Path::new("/usr/bin/tiller")).unwrap(),
            "/usr/bin/tiller --in-the-tray"
        );
        assert_eq!(
            format_exec(Path::new("/opt/My Apps/tiller")).unwrap(),
            r#""/opt/My Apps/tiller" --in-the-tray"#
        );
        assert_eq!(
            format_exec(Path::new(r#"/opt/a"b$c`d\e f/tiller"#)).unwrap(),
            r#""/opt/a\\"b\\$c\\`d\\\\e f/tiller" --in-the-tray"#
        );
        assert_eq!(
            format_exec(Path::new("/opt/100%/tiller")).unwrap(),
            "/opt/100%%/tiller --in-the-tray"
        );
        assert_eq!(
            format_exec(Path::new("/opt/100% fun's/tiller")).unwrap(),
            r#""/opt/100%% fun's/tiller" --in-the-tray"#
        );
    }

    #[test]
    fn an_updated_binary_drops_the_deleted_suffix_from_proc_self_exe() {
        assert_eq!(
            format_exec(Path::new("/usr/bin/tiller (deleted)")).unwrap(),
            "/usr/bin/tiller --in-the-tray"
        );
        assert_eq!(
            format_exec(Path::new("/opt/My Apps/tiller (deleted)")).unwrap(),
            r#""/opt/My Apps/tiller" --in-the-tray"#
        );
    }

    #[test]
    fn paths_that_a_desktop_entry_cannot_hold_are_refused() {
        let folder = tempfile::tempdir().unwrap();
        let non_utf8 = PathBuf::from(OsString::from_vec(b"/opt/\xff/tiller".to_vec()));

        assert!(matches!(
            format_exec(&non_utf8),
            Err(DesktopError::ProgramPathNotUtf8)
        ));
        assert!(matches!(
            format_exec(Path::new("relative/tiller")),
            Err(DesktopError::ProgramPathNotAbsolute { .. })
        ));
        assert!(matches!(
            format_exec(Path::new("/opt/line\nbreak/tiller")),
            Err(DesktopError::ProgramPathHasControlCharacters)
        ));
        assert!(matches!(
            format_exec(Path::new("/opt/tab\there/tiller")),
            Err(DesktopError::ProgramPathHasControlCharacters)
        ));

        let autostart = Autostart::in_folder(
            folder.path().join("autostart"),
            PathBuf::from("/opt/bad\npath/tiller"),
        );

        assert!(matches!(
            autostart.set(true),
            Err(DesktopError::ProgramPathHasControlCharacters)
        ));
        assert!(!folder.path().join("autostart").exists());
    }

    #[test]
    fn a_file_that_is_not_ours_is_never_overwritten_nor_removed() {
        let folder = tempfile::tempdir().unwrap();
        let autostart_dir = folder.path().join("autostart");
        let file = autostart_dir.join(FILE_NAME);
        let foreign =
            "[Desktop Entry]\nType=Application\nName=tiller\nExec=/usr/local/bin/tiller\n";

        fs::create_dir_all(&autostart_dir).unwrap();
        fs::write(&file, foreign).unwrap();

        let autostart = autostart_in(&folder, "/usr/bin/tiller");

        assert_eq!(autostart.read().unwrap(), Standing::Foreign);
        assert!(matches!(
            autostart.set(true),
            Err(DesktopError::AutostartIsForeign { .. })
        ));
        assert!(matches!(
            autostart.set(false),
            Err(DesktopError::AutostartIsForeign { .. })
        ));
        assert_eq!(fs::read_to_string(&file).unwrap(), foreign);
    }

    #[test]
    fn a_link_out_of_the_folder_is_never_followed_overwritten_nor_removed() {
        let folder = tempfile::tempdir().unwrap();
        let outside = folder.path().join("outside.desktop");
        let autostart_dir = folder.path().join("autostart");
        let link = autostart_dir.join(FILE_NAME);
        let target_text =
            "[Desktop Entry]\nType=Application\nName=tiller\nX-Tiller-Autostart=true\n";

        fs::write(&outside, target_text).unwrap();
        fs::create_dir_all(&autostart_dir).unwrap();
        symlink(&outside, &link).unwrap();

        let autostart = autostart_in(&folder, "/usr/bin/tiller");

        assert_eq!(autostart.read().unwrap(), Standing::Foreign);
        assert!(matches!(
            autostart.set(true),
            Err(DesktopError::AutostartIsForeign { .. })
        ));
        assert!(matches!(
            autostart.set(false),
            Err(DesktopError::AutostartIsForeign { .. })
        ));
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_to_string(&outside).unwrap(), target_text);
    }

    #[test]
    fn an_entry_switched_off_by_the_desktop_reads_as_off_and_can_be_turned_back_on() {
        let folder = tempfile::tempdir().unwrap();
        let autostart = autostart_in(&folder, "/usr/bin/tiller");
        let file = folder.path().join("autostart").join(FILE_NAME);

        for flag in ["Hidden=true\n", "X-GNOME-Autostart-enabled=false\n"] {
            autostart.set(true).unwrap();

            let mut text = fs::read_to_string(&file).unwrap();

            text.push_str(flag);
            fs::write(&file, &text).unwrap();

            assert_eq!(autostart.read().unwrap(), Standing::Off, "{flag}");

            autostart.set(true).unwrap();

            assert_eq!(autostart.read().unwrap(), Standing::On, "{flag}");
            assert!(!fs::read_to_string(&file).unwrap().contains(flag));
        }

        autostart.set(true).unwrap();

        let mut text = fs::read_to_string(&file).unwrap();

        text.push_str("Hidden=true\n");
        fs::write(&file, &text).unwrap();

        assert_eq!(autostart.set(false).unwrap(), Standing::Off);
        assert!(!file.exists());
    }

    #[test]
    fn our_mark_outside_desktop_entry_or_in_a_hash_line_does_not_count() {
        let in_other_section =
            "[Desktop Entry]\nType=Application\n[Other]\nX-Tiller-Autostart=true\n";
        let hashed = "[Desktop Entry]\nType=Application\n# X-Tiller-Autostart=true\n";

        assert_eq!(parse_entry(in_other_section), Entry::Foreign);
        assert_eq!(parse_entry(hashed), Entry::Foreign);
    }
}
