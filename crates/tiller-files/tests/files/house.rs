use std::{
    env, fs,
    os::unix::fs::MetadataExt as _,
    path::{Path, PathBuf},
    sync::Arc,
};

use parking_lot::Mutex;
use tempfile::TempDir;
use tiller_files::{
    Access, Address, Destination, Files, InUse, Linked, RelativePath, Reserved, Root, Usage,
};

#[derive(Debug, Default)]
pub struct Printing(Mutex<InUse>);

impl Printing {
    pub fn set(&self, in_use: InUse) {
        *self.0.lock() = in_use;
    }

    pub fn of(&self, address: &Address) {
        self.set(InUse::File {
            root: address.root.clone(),
            path: address.path.as_path().to_owned(),
        });
    }
}

impl Usage for Printing {
    fn in_use(&self) -> InUse {
        self.0.lock().clone()
    }
}

pub struct House {
    pub printing: Arc<Printing>,
    pub files: Arc<Files>,
    pub folder: TempDir,
}

impl House {
    pub fn build() -> Self {
        Self::within(&env::temp_dir())
    }

    pub fn within(place: &Path) -> Self {
        Self::built(place, &[])
    }

    pub fn following_links_into(folders: &[&str]) -> Self {
        Self::built(&env::temp_dir(), folders)
    }

    fn built(place: &Path, linked: &[&str]) -> Self {
        let folder = tempfile::tempdir_in(place).unwrap();
        let at = |name: &str| folder.path().join(name);

        for name in ["logs", "docs", "outside", "gcodes", "gcodes/vault"] {
            fs::create_dir(at(name)).unwrap();
        }

        fs::write(at("outside/secret"), "secret").unwrap();

        let roots = [
            Root::new("gcodes", at("gcodes"), Access::ReadWrite),
            Root::new("config", at("config"), Access::ReadWrite),
            Root::new("logs", at("logs"), Access::ReadOnly),
            Root::new("docs", at("docs"), Access::ReadOnly),
            Root::new("absent", at("absent"), Access::ReadOnly),
        ];
        let reserved = [Reserved::new("vault", at("gcodes/vault"))];
        let linked = linked.iter().map(|name| at(name)).collect::<Vec<_>>();

        let linked = Linked::apart_from(&linked, &roots, &reserved, &[]).unwrap();

        let printing = Arc::<Printing>::default();
        let files = Files::open(roots, reserved, printing.clone()).following_links_into(linked);

        Self {
            printing,
            files: Arc::new(files),
            folder,
        }
    }

    pub fn at(&self, path: &str) -> PathBuf {
        self.folder.path().join(path)
    }

    pub fn put(&self, path: &str, text: &str) {
        let path = self.at(path);

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    pub fn text(&self, path: &str) -> String {
        fs::read_to_string(self.at(path)).unwrap()
    }

    pub fn everything_in(&self, path: &str) -> Vec<String> {
        let mut names = fs::read_dir(self.at(path))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect::<Vec<_>>();

        names.sort();

        names
    }
}

pub fn address(text: &str) -> Address {
    Address::parse(text).unwrap()
}

pub fn destination(text: &str) -> Destination {
    let address = address(text);

    Destination {
        root: address.root,
        folder: RelativePath::default(),
        name: address.path,
        checksum: None,
    }
}

pub fn another_disk(than: &Path) -> TempDir {
    let elsewhere = tempfile::tempdir_in("/dev/shm").unwrap();
    let disk = |path: &Path| fs::metadata(path).unwrap().dev();

    assert_ne!(disk(elsewhere.path()), disk(than));

    elsewhere
}
