#![no_main]

use std::{io::ErrorKind, sync::LazyLock};

use libfuzzer_sys::fuzz_target;
use tiller_firmware::FirmwareError;
use tiller_fuzz::{PretendKlipper, pieces};
use tiller_klippy::{Bridge, Klippy, KlippyError};
use tokio::{io::AsyncWriteExt as _, net::UnixStream, runtime::Runtime, select};

const TERMINATOR: u8 = 0x03;

struct Bench {
    runtime: Runtime,
    klipper: PretendKlipper,
    klippy: Klippy,
    _kept_open: UnixStream,
}

static BENCH: LazyLock<Bench> = LazyLock::new(|| {
    let (runtime, klipper) = PretendKlipper::listening();

    let (klippy, kept_open) = runtime.block_on(async {
        let klippy = klipper.meet();
        let kept_open = klipper.hear_from_somebody().await;

        PretendKlipper::until_read().await;

        (klippy, kept_open)
    });

    Bench {
        runtime,
        klipper,
        klippy,
        _kept_open: kept_open,
    }
});

async fn read_through_a_bridge(bench: &Bench, bytes: &[u8]) -> Vec<Vec<u8>> {
    let Bridge { mut reader, .. } = bench.klippy.bridge().await.unwrap();
    let mut klipper = bench.klipper.hear_from_somebody().await;

    let mut read = Vec::new();

    for piece in pieces(bytes) {
        klipper.write_all(piece).await.unwrap();

        loop {
            select! {
                biased;
                message = reader.next() => read.push(message.unwrap()),
                () = PretendKlipper::until_read() => break,
            }
        }
    }

    drop(klipper);

    loop {
        match reader.next().await {
            Ok(message) => read.push(message),
            Err(KlippyError::Firmware(FirmwareError::HungUp)) => return read,
            Err(KlippyError::Read(error)) if error.kind() == ErrorKind::BrokenPipe => return read,
            Err(error) => panic!("{error}"),
        }
    }
}

fuzz_target!(|bytes: &[u8]| {
    let read = BENCH.runtime.block_on(read_through_a_bridge(&BENCH, bytes));

    let mut sent = bytes.split(|byte| *byte == TERMINATOR).collect::<Vec<_>>();

    sent.pop();

    assert_eq!(read, sent);
});
