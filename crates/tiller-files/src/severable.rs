use std::{
    io::{self, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub(crate) struct Severable<W> {
    into: W,
    is_cut: Arc<AtomicBool>,
}

pub(crate) struct CutOnDrop(Arc<AtomicBool>);

impl<W: Write> Severable<W> {
    pub fn new(into: W) -> (Self, CutOnDrop) {
        let is_cut = Arc::new(AtomicBool::new(false));
        let cut = CutOnDrop(Arc::clone(&is_cut));

        (Self { into, is_cut }, cut)
    }

    fn is_cut(&self) -> bool {
        self.is_cut.load(Ordering::Relaxed)
    }

    fn cut_after_a_failure<T>(&self, done: io::Result<T>) -> io::Result<T> {
        done.inspect_err(|error| {
            if error.kind() != io::ErrorKind::Interrupted {
                self.is_cut.store(true, Ordering::Relaxed);
            }
        })
    }
}

impl<W: Write> Write for Severable<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.is_cut() {
            return Ok(bytes.len());
        }

        let written = self.into.write(bytes);

        self.cut_after_a_failure(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.is_cut() {
            return Ok(());
        }

        let flushed = self.into.flush();

        self.cut_after_a_failure(flushed)
    }
}

impl Drop for CutOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}
