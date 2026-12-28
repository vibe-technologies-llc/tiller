use std::time::Duration;

use serde_json::json;
use tiller_client::{ArchiveWords, CallError, Download, DownloadWay, FileDeed, OfferedDeed, Tone};
use tiller_protocol::{
    ErrorCode, RpcError, Secret,
    calls::files::{PackFiles, PackedFiles},
};

use super::{Bench, a_gcode, a_text, path};

fn with_tiller() -> Bench {
    let mut bench = Bench::new(&[
        ("gcodes/benchy.gcode", a_gcode(3000.0, 12.0)),
        ("gcodes/notes.txt", a_text(20)),
        ("gcodes/parts/clip.gcode", a_gcode(60.0, 0.5)),
    ]);

    bench.components.push("tiller");
    bench.connect();
    bench.open("gcodes");
    bench
}

fn download_offer(offered: &[OfferedDeed]) -> Option<&OfferedDeed> {
    offered.iter().find(|one| one.deed == FileDeed::Download)
}

#[test]
fn download_is_offered_for_several_items_and_for_one_folder_and_allowed_during_a_print() {
    let mut bench = with_tiller();

    bench.prints("benchy.gcode");

    let several = [path("gcodes/benchy.gcode"), path("gcodes/parts")];
    let offered = FileDeed::with_several(&bench.session, &several);
    let download = download_offer(&offered).unwrap();

    assert_eq!(download.refused, None);

    let one_folder = FileDeed::with_one(&bench.session, &path("gcodes/parts"));

    assert_eq!(download_offer(&one_folder).unwrap().refused, None);

    let one_folder_selected = FileDeed::with_several(&bench.session, &[path("gcodes/parts")]);

    assert_eq!(download_offer(&one_folder_selected).unwrap().refused, None);
}

#[test]
fn one_file_keeps_its_plain_download_while_several_or_a_folder_make_a_pack_call() {
    let bench = with_tiller();

    let single = FileDeed::download_way(&bench.session, &[path("gcodes/benchy.gcode")]).unwrap();

    assert!(
        matches!(single, DownloadWay::Direct(ref file) if file.as_str() == "gcodes/benchy.gcode")
    );

    let folder = FileDeed::download_way(&bench.session, &[path("gcodes/parts")]).unwrap();

    assert!(matches!(
        folder,
        DownloadWay::Pack(PackFiles { ref items }) if items == &["gcodes/parts"]
    ));

    let mixed = FileDeed::download_way(
        &bench.session,
        &[
            path("gcodes/benchy.gcode"),
            path("gcodes/parts"),
            path("gcodes/parts/clip.gcode"),
        ],
    )
    .unwrap();

    assert!(matches!(
        mixed,
        DownloadWay::Pack(PackFiles { ref items })
            if items == &["gcodes/benchy.gcode", "gcodes/parts"]
    ));
}

#[test]
fn stock_moonraker_refuses_packing_but_still_downloads_one_file() {
    let mut bench = Bench::live(&[
        ("gcodes/benchy.gcode", a_gcode(3000.0, 12.0)),
        ("gcodes/notes.txt", a_text(20)),
        ("gcodes/parts/clip.gcode", a_gcode(60.0, 0.5)),
    ]);

    bench.open("gcodes");

    let one_file = FileDeed::with_one(&bench.session, &path("gcodes/benchy.gcode"));
    let one_file_chosen = FileDeed::with_several(&bench.session, &[path("gcodes/benchy.gcode")]);
    let one_folder = FileDeed::with_one(&bench.session, &path("gcodes/parts"));
    let several = FileDeed::with_several(
        &bench.session,
        &[path("gcodes/benchy.gcode"), path("gcodes/notes.txt")],
    );

    assert_eq!(download_offer(&one_file).unwrap().refused, None);
    assert_eq!(download_offer(&one_file_chosen).unwrap().refused, None);
    assert_eq!(
        download_offer(&one_folder).unwrap().refused.as_deref(),
        Some("This server does not pack files into an archive")
    );
    assert_eq!(
        download_offer(&several).unwrap().refused.as_deref(),
        Some("This server does not pack files into an archive")
    );
}

#[test]
fn an_older_tillerd_without_pack_is_told_to_be_updated() {
    let missing = CallError::Refused(RpcError {
        code: ErrorCode::METHOD_NOT_FOUND,
        message: "Method not found".to_owned(),
    });
    let other = CallError::Refused(RpcError {
        code: ErrorCode::INVALID_PARAMS,
        message: "no items given".to_owned(),
    });

    assert_eq!(
        ArchiveWords::problem(&missing),
        "This tillerd cannot pack files yet. Update it first."
    );
    assert_eq!(ArchiveWords::problem(&other), "No items given.");
}

#[test]
fn the_packed_address_never_appears_in_debug() {
    let secret = "/tiller/files/packed/super-secret-256-bit-token";
    let packed = PackedFiles {
        path: Secret::new(secret),
        filename: "tiller-20261228.zip".to_owned(),
    };

    assert!(!format!("{packed:?}").contains("super-secret"));

    let mut bench = with_tiller();

    let call = match FileDeed::download_way(
        &bench.session,
        &[path("gcodes/benchy.gcode"), path("gcodes/notes.txt")],
    )
    .unwrap()
    {
        DownloadWay::Pack(call) => call,
        DownloadWay::Direct(_) => panic!("expected a pack call"),
    };
    let ticket = bench.session.call(&call).unwrap();
    let frame = bench.session.next_frame().unwrap();
    let id = serde_json::from_str::<serde_json::Value>(&frame).unwrap()["id"].clone();
    let reply = json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": {
            "path": secret,
            "filename": "tiller-20261228.zip"
        }
    });

    bench
        .session
        .received(Duration::from_secs(1), &reply.to_string())
        .unwrap();

    assert!(!format!("{ticket:?}").contains("super-secret"));
    assert_eq!(
        ticket.outcome().unwrap().as_ref().unwrap().path.reveal(),
        secret
    );
}

#[test]
fn an_unknown_size_download_shows_bytes_without_a_share() {
    let mut download = Download::of_unknown_size("archive.zip", Duration::from_secs(10));

    let initial = download.shown(Duration::from_secs(10));

    assert_eq!(initial.words, "0 B downloaded");
    assert_eq!(initial.fraction, None);
    assert_eq!(initial.tone, Tone::Good);
    assert!(initial.can_be_called_off);

    download.has_moved(1_500_000);

    let moving = download.shown(Duration::from_secs(14));

    assert_eq!(moving.words, "1.5 MB downloaded");
    assert_eq!(moving.fraction, None);
    assert!(moving.can_be_called_off);

    download.end(Ok(()));

    let done = download.shown(Duration::from_secs(15));

    assert_eq!(done.words, "Downloaded, 1.5 MB");
    assert_eq!(done.fraction, None);
    assert!(!done.can_be_called_off);
}

#[test]
fn suggested_archive_name_matches_the_servers_shape() {
    let moment = Duration::from_secs(1_798_495_465);

    assert_eq!(
        ArchiveWords::suggested_name(moment, |_| 0),
        "collection-20261228-220425.zip"
    );
    assert_eq!(
        ArchiveWords::suggested_name(moment, |_| 3600),
        "collection-20261228-230425.zip"
    );
}
