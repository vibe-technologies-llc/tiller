use std::{
    fs::File,
    io,
    ops::Bound,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use redb::{BackendError, StorageBackend, backends::FileBackend};

use super::*;

const ENDLESS: usize = usize::MAX;
const MOST_WRITES: usize = 1000;

#[derive(Clone, Debug)]
struct Room(Arc<AtomicUsize>);

impl Room {
    fn endless() -> Self {
        Self(Arc::new(AtomicUsize::new(ENDLESS)))
    }

    fn lasts_for(&self, writes: usize) {
        self.0.store(writes, Ordering::SeqCst);
    }

    fn take(&self) -> Result<(), BackendError> {
        self.0
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |left| match left {
                ENDLESS => Some(ENDLESS),
                left => left.checked_sub(1),
            })
            .map(drop)
            .map_err(|_| BackendError::Io(io::ErrorKind::StorageFull.into()))
    }
}

#[derive(Debug)]
struct FillingDisk {
    file: FileBackend,
    room: Room,
}

impl StorageBackend for FillingDisk {
    fn len(&self) -> Result<u64, BackendError> {
        self.file.len()
    }

    fn read(&self, offset: u64, out: &mut [u8]) -> Result<(), BackendError> {
        self.file.read(offset, out)
    }

    fn set_len(&self, len: u64) -> Result<(), BackendError> {
        self.room.take()?;
        self.file.set_len(len)
    }

    fn sync_data(&self) -> Result<(), BackendError> {
        self.room.take()?;
        self.file.sync_data()
    }

    fn write(&self, offset: u64, data: &[u8]) -> Result<(), BackendError> {
        self.room.take()?;
        self.file.write(offset, data)
    }

    fn close(&self) -> Result<(), BackendError> {
        self.file.close()
    }

    fn try_lock_range(&self, start: Bound<u64>, end: Bound<u64>) -> Result<bool, BackendError> {
        self.file.try_lock_range(start, end)
    }

    fn unlock_range(&self, start: Bound<u64>, end: Bound<u64>) -> Result<(), BackendError> {
        self.file.unlock_range(start, end)
    }

    fn query_lock_range(&self, start: Bound<u64>, end: Bound<u64>) -> Result<bool, BackendError> {
        self.file.query_lock_range(start, end)
    }

    fn try_lock_shared_range(
        &self,
        start: Bound<u64>,
        end: Bound<u64>,
    ) -> Result<bool, BackendError> {
        self.file.try_lock_shared_range(start, end)
    }
}

fn on_a_filling_disk() -> (Bench, Room) {
    let Bench { store, home } = Bench::new();
    let path = home.path().join(FILE);

    drop(store);

    let room = Room::endless();
    let disk = FillingDisk {
        file: FileBackend::new(File::options().read(true).write(true).open(path).unwrap()),
        room: room.clone(),
    };
    let database = careful().create_with_backend(disk).unwrap();
    let store = Store::around(database, home.path(), Bounds::default()).unwrap();

    (Bench { store, home }, room)
}

fn opened_again(Bench { store, home }: Bench) -> Bench {
    let place = store.place();

    drop(store);

    Bench {
        store: place.open_again().unwrap(),
        home,
    }
}

#[test]
fn whatever_write_the_disk_fills_up_at_nothing_acknowledged_is_lost() {
    for writes in 0..60 {
        let (bench, room) = on_a_filling_disk();

        assert!(!bench.store.must_be_opened_again());

        room.lasts_for(writes);

        let acknowledged = (0..MOST_WRITES)
            .take_while(|number| bench.put("app", &number.to_string(), *number).is_ok())
            .count();

        room.lasts_for(ENDLESS);

        assert!(bench.store.must_be_opened_again(), "{writes}");
        assert!(bench.put("app", "late", 1).is_err(), "{writes}");

        let bench = opened_again(bench);

        assert!(!bench.store.must_be_opened_again(), "{writes}");

        bench.put("app", "again", 1).unwrap();

        let kept = bench.whole("app");
        let count = kept.as_object().unwrap().len() - 1;

        assert!((0..acknowledged).all(|number| kept[number.to_string()] == number));
        assert!((acknowledged..=acknowledged + 1).contains(&count), "{kept}");
    }
}

#[test]
fn a_store_that_is_gone_or_damaged_is_not_begun_anew() {
    let Bench { store, home } = Bench::new();
    let place = store.place();
    let path = home.path().join(FILE);

    drop(store);

    fs::write(&path, "").unwrap();

    assert!(matches!(place.open_again(), Err(StoreError::Open { .. })));
    assert_eq!(fs::read(&path).unwrap(), b"");

    fs::remove_file(&path).unwrap();

    assert!(matches!(place.open_again(), Err(StoreError::Open { .. })));
    assert!(!path.exists());
}

#[test]
fn a_job_whose_beginning_may_have_been_written_is_not_begun_twice() {
    let bench = Bench::new();

    let first = bench.store.keep_job(None, &job(1.0)).unwrap();
    let again = bench.store.keep_job(None, &job(1.0)).unwrap();
    let over = bench.store.keep_job(None, &ended(1.0)).unwrap();
    let over_again = bench.store.keep_job(None, &ended(1.0)).unwrap();

    assert_eq!([again, over, over_again], [first; 3]);
    assert_eq!(bench.store.job_totals().unwrap().jobs, 1);
    assert_eq!(bench.store.keep_job(None, &job(2.0)).unwrap(), first + 1);
}
