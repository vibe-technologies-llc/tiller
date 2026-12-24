use tiller_client::{UploadStage, Uploads};

use super::{Bench, NOW, path};

struct Sending {
    bench: Bench,
    uploads: Uploads,
}

impl Sending {
    fn into(folder: &str, names: &[&str]) -> Self {
        let mut bench = Bench::usual();
        let mut uploads = Uploads::default();

        bench.open("gcodes");

        for name in names {
            uploads.add(&path(folder), name, 1000);
        }

        let mut sending = Self { bench, uploads };

        sending.go_on();
        sending
    }

    fn go_on(&mut self) {
        for folder in self.uploads.folders_to_read(&self.bench.session) {
            self.bench
                .session
                .look_into_folder(&folder, tiller_client::Depth::Here);
        }

        self.bench.converse();
        self.uploads.check(&self.bench.session);
    }

    fn begin(&mut self) -> Option<String> {
        self.uploads
            .begin_the_next(&self.bench.session, NOW)
            .map(|upload| upload.name)
    }

    fn end(&mut self, name: &str, outcome: Result<(), String>) {
        let id = self
            .uploads
            .shown(NOW)
            .iter()
            .find(|shown| shown.transfer.name == name)
            .unwrap()
            .id;

        self.uploads.end(id, outcome);
    }

    fn words(&self) -> Vec<String> {
        self.uploads
            .shown(NOW)
            .into_iter()
            .map(|shown| shown.transfer.words)
            .collect()
    }
}

#[test]
fn several_files_go_one_after_another_and_a_refusal_holds_up_none() {
    let mut sending = Sending::into("gcodes/parts", &["a.gcode", "b.gcode", "c.gcode"]);

    assert_eq!(sending.uploads.question(), None);
    assert_eq!(sending.begin().as_deref(), Some("a.gcode"));
    assert_eq!(sending.begin(), None);

    sending.end("a.gcode", Err("No space left".to_owned()));

    assert_eq!(sending.begin().as_deref(), Some("b.gcode"));

    let third = sending.uploads.shown(NOW)[2].id;

    sending.uploads.call_off(third);
    sending.end("b.gcode", Ok(()));

    assert_eq!(sending.begin(), None);
    assert_eq!(
        sending.words(),
        ["No space left", "Uploaded, 1.0 kB", "Called off"]
    );
    assert_eq!(sending.uploads.words(), "1 file not uploaded");
}

#[test]
fn a_file_of_the_same_name_is_replaced_only_after_a_yes() {
    let mut sending = Sending::into("gcodes", &["benchy.gcode", "new.gcode"]);

    assert_eq!(
        sending.uploads.question().unwrap().title,
        "Replace benchy.gcode in G-codes?"
    );
    assert_eq!(sending.begin().as_deref(), Some("new.gcode"));

    sending.uploads.answer(false);
    sending.end("new.gcode", Ok(()));

    assert_eq!(sending.begin(), None);

    let again = sending.uploads.add(&path("gcodes"), "benchy.gcode", 5);

    sending.go_on();
    sending.uploads.answer(true);

    assert_eq!(sending.begin().as_deref(), Some("benchy.gcode"));
    assert_eq!(
        sending.uploads.get(again).unwrap().stage,
        UploadStage::Sending
    );
}

#[test]
fn a_package_is_compared_by_the_name_its_gcode_gets() {
    let sending = Sending::into("gcodes", &["benchy.ufp"]);

    assert_eq!(
        sending.uploads.question().unwrap().title,
        "Replace benchy.gcode in G-codes?"
    );
}

#[test]
fn a_name_taken_while_others_were_sent_is_asked_about_before_it_is_its_turn() {
    let mut sending = Sending::into("gcodes", &["a.gcode", "b.gcode"]);

    sending.begin();
    sending.end("a.gcode", Ok(()));
    sending.bench.hear("create_file", "gcodes/b.gcode", None);

    assert_eq!(sending.begin(), None);
    assert!(sending.uploads.question().is_some());
}

#[test]
fn what_cannot_be_uploaded_says_so_at_once() {
    let into_logs = Sending::into("logs", &["a.log"]);
    let as_a_folder = Sending::into("gcodes", &["parts"]);
    let mut over_the_print = Sending::into("gcodes", &[]);

    over_the_print.bench.prints("benchy.gcode");
    over_the_print
        .uploads
        .add(&path("gcodes"), "benchy.gcode", 1);
    over_the_print.go_on();

    assert_eq!(
        into_logs.words(),
        ["The server lets nobody change this folder"]
    );
    assert_eq!(as_a_folder.words(), ["There is a parts here already"]);
    assert_eq!(over_the_print.words(), ["benchy.gcode is being printed"]);
}

#[test]
fn progress_tells_how_much_is_sent_and_how_long_the_rest_takes() {
    let mut sending = Sending::into("gcodes", &["a.gcode"]);

    sending.begin();

    let id = sending.uploads.shown(NOW)[0].id;
    let later = NOW + std::time::Duration::from_secs(10);

    sending.uploads.has_sent(id, 250);

    let shown = &sending.uploads.shown(later)[0];

    assert_eq!(shown.transfer.words, "25 % of 1.0 kB, 30 s left");
    assert_eq!(shown.transfer.fraction, Some(0.25));

    sending.uploads.has_sent(id, 1000);

    assert_eq!(
        sending.uploads.shown(later)[0].transfer.words,
        "Sent. The server reads it"
    );
}
