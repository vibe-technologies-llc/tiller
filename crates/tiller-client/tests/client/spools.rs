use std::time::Duration;

use serde_json::{Value, json};
use tiller_client::{
    Action, Reason, Session, SessionOptions, SpoolCard, SpoolChoice, SpoolDeed, SpoolPicker,
    SpoolReason,
};
use tiller_protocol::calls::server::ClientKind;
use tiller_theme::Colour;

const NOW: Duration = Duration::from_hours(499_475);
const STATUS: &str = "server.spoolman.status";
const CHOOSE: &str = "server.spoolman.post_spool_id";
const PROXY: &str = "server.spoolman.proxy";

struct Bench {
    session: Session,
    components: Vec<&'static str>,
    job: &'static str,
    is_connected: bool,
    active: Option<i64>,
    pending: Value,
    spools: Vec<Value>,
    refusal: Option<&'static str>,
    asked: Vec<(String, Value)>,
}

fn spool(id: i64, vendor: &str, name: &str, material: &str, colour: &str) -> Value {
    json!({
        "id": id, "remaining_weight": 620.0, "initial_weight": 1000.0, "location": "Shelf 2",
        "filament": {
            "name": name, "material": material, "color_hex": colour, "vendor": {"name": vendor}
        }
    })
}

impl Bench {
    fn new() -> Self {
        Self {
            session: Session::new(SessionOptions::new("test", "1", ClientKind::Other)),
            components: vec!["spoolman"],
            job: "standby",
            is_connected: true,
            active: None,
            pending: json!([]),
            spools: vec![
                spool(3, "Prusament", "Galaxy Black", "PLA", "1b1b1f"),
                spool(7, "Fillamentum", "Traffic Röd", "PETG", "c0392b"),
            ],
            refusal: None,
            asked: Vec::new(),
        }
    }

    fn printing(mut self) -> Self {
        self.job = "printing";
        self
    }

    fn with_active(mut self, spool: i64) -> Self {
        self.active = Some(spool);
        self
    }

    fn away(mut self) -> Self {
        self.is_connected = false;
        self
    }

    fn open(mut self) -> Self {
        self.session.opened(NOW);
        self.session.read_spools();
        self.converse();
        self
    }

    fn listing(mut self) -> Self {
        self.session.open_the_spool_list();
        self.converse();
        self
    }

    fn converse(&mut self) {
        while let Some(frame) = self.session.next_frame() {
            let request: Value = serde_json::from_str(&frame).unwrap();
            let method = request["method"].as_str().unwrap().to_owned();

            let mut answer = self.answer(&method, &request["params"]);

            answer["jsonrpc"] = json!("2.0");
            answer["id"] = request["id"].clone();

            self.asked.push((method, request["params"].clone()));
            self.session.received(NOW, &answer.to_string()).unwrap();
        }
    }

    fn answer(&mut self, method: &str, params: &Value) -> Value {
        if let Some(words) = self.refusal.filter(|_| method == CHOOSE) {
            return json!({"error": {"code": 400, "message": words}});
        }

        let result = match method {
            "server.info" => json!({
                "klippy_connected": true, "klippy_state": "ready",
                "moonraker_version": "v0.9.3", "components": self.components
            }),
            "printer.info" => json!({"state": "ready", "state_message": ""}),
            "printer.objects.list" => json!({"objects": ["print_stats", "pause_resume"]}),
            "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": {
                "print_stats": {"state": self.job, "filename": "benchy.gcode"},
                "pause_resume": {"is_paused": false}
            }}),
            "server.gcode_store" => json!({"gcode_store": []}),
            "server.temperature_store" => json!({}),
            STATUS => json!({
                "spoolman_connected": self.is_connected,
                "pending_reports": self.pending,
                "spool_id": self.active
            }),

            CHOOSE => {
                self.active = params["spool_id"].as_i64();
                json!({"spool_id": self.active})
            }

            PROXY => self.proxied(params["path"].as_str().unwrap()),
            _ => return json!({"error": {"code": -32601, "message": "Method not found"}}),
        };

        json!({"result": result})
    }

    fn proxied(&self, path: &str) -> Value {
        let found = match path.strip_prefix("/v1/spool/") {
            Some(id) => self
                .spools
                .iter()
                .find(|spool| spool["id"] == id.parse::<i64>().unwrap())
                .cloned(),
            None => Some(json!(self.spools)),
        };

        match found {
            Some(response) => json!({"response": response, "error": null}),
            None => json!({
                "response": null,
                "error": {"status_code": 404, "message": "No spool with that ID"}
            }),
        }
    }

    fn hear(&mut self, method: &str, params: &Value) {
        let told = json!({"jsonrpc": "2.0", "method": method, "params": [params]});

        self.session.received(NOW, &told.to_string()).unwrap();
        self.converse();
    }

    fn report(&mut self, status: &Value) {
        let told =
            json!({"jsonrpc": "2.0", "method": "notify_status_update", "params": [status, 2.0]});

        self.session.received(NOW, &told.to_string()).unwrap();
        self.converse();
    }

    fn times_asked(&self, method: &str) -> usize {
        self.asked
            .iter()
            .filter(|(asked, _)| asked == method)
            .count()
    }

    fn press(&mut self, deed: SpoolDeed) {
        self.session.press(NOW, &deed.into(), None).unwrap();
        self.converse();
    }

    fn reason(&self, deed: SpoolDeed) -> Option<Reason> {
        self.session.offer(&deed.into()).reason().cloned()
    }

    fn card(&self) -> SpoolCard {
        SpoolCard::of(&self.session)
    }

    fn title(&self) -> Option<String> {
        self.card().spool.map(|spool| spool.title)
    }

    fn rows(&self, search: &str) -> Vec<SpoolChoice> {
        let mut picker = SpoolPicker::default();

        picker.search_for(search.to_owned());
        picker.choices(&self.session).rows
    }

    fn found(&self, search: &str) -> Vec<i64> {
        self.rows(search)
            .into_iter()
            .filter_map(|row| row.spool.map(|spool| spool.id))
            .collect()
    }
}

fn choose(id: i64) -> SpoolDeed {
    SpoolDeed::Choose {
        id,
        name: "Prusament Galaxy Black".to_owned(),
    }
}

#[test]
fn a_server_without_spoolman_is_not_asked_about_spools() {
    let mut bench = Bench::new();

    bench.components = Vec::new();

    let bench = bench.open().listing();

    assert!(!bench.session.spools().is_served());
    assert_eq!(bench.times_asked(STATUS), 0);
    assert_eq!(bench.times_asked(PROXY), 0);
    assert_eq!(
        bench.reason(choose(3)),
        Some(SpoolReason::NoSpoolman.into())
    );
}

#[test]
fn without_an_active_spool_the_card_says_so() {
    let bench = Bench::new().open();

    let card = bench.card();

    assert_eq!(card.spool, None);
    assert_eq!(
        card.words.as_deref(),
        Some("No spool is chosen, so nothing is counted.")
    );
    assert_eq!(card.change_refused, None);
}

#[test]
fn the_active_spool_is_shown_with_what_is_left_and_what_is_not_reported() {
    let mut bench = Bench::new().with_active(3);

    bench.pending = json!([{"spool_id": 3, "filament_used": 1200.0}]);

    let card = bench.open().card();
    let spool = card.spool.unwrap();

    assert_eq!(spool.title, "Prusament Galaxy Black");
    assert_eq!(spool.material.as_deref(), Some("PLA"));
    assert_eq!(spool.colours, [Colour::hex(0x1b_1b1f)]);
    assert_eq!(spool.left.as_deref(), Some("620.0 g left"));
    assert_eq!(spool.share, Some(0.62));
    assert!(card.unreported.unwrap().ends_with("not reported yet"));
}

#[test]
fn a_spool_is_chosen_and_taken_away() {
    let mut bench = Bench::new().open();

    bench.press(choose(3));

    assert_eq!(bench.title().as_deref(), Some("Prusament Galaxy Black"));
    assert_eq!(
        bench.reason(choose(3)),
        Some(SpoolReason::ChosenAlready.into())
    );

    bench.press(SpoolDeed::TakeAway);

    assert_eq!(bench.title(), None);
    assert_eq!(
        bench.reason(SpoolDeed::TakeAway),
        Some(SpoolReason::NoneChosenAlready.into())
    );
}

#[test]
fn what_another_app_chooses_is_seen_at_once() {
    let mut bench = Bench::new().with_active(3).open();

    bench.active = Some(7);
    bench.hear("notify_active_spool_set", &json!({"spool_id": 7}));

    assert_eq!(bench.title().as_deref(), Some("Fillamentum Traffic Röd"));
}

#[test]
fn a_refused_choice_leaves_what_was_chosen() {
    let mut bench = Bench::new().with_active(3).open();

    bench.refusal = Some("Spoolman said no");
    bench.press(choose(7));

    assert_eq!(bench.title().as_deref(), Some("Prusament Galaxy Black"));
}

#[test]
fn while_spoolman_is_away_what_was_known_stays_and_nothing_is_changed() {
    let mut bench = Bench::new().with_active(3).open();

    bench.is_connected = false;
    bench.hear(
        "notify_spoolman_status_changed",
        &json!({"spoolman_connected": false}),
    );

    let card = bench.card();

    assert!(card.spool.is_some());
    assert_eq!(
        card.away,
        Some("Spoolman is away. This is what was known last.")
    );
    assert_eq!(bench.reason(choose(7)), Some(SpoolReason::Away.into()));
}

#[test]
fn spoolman_that_was_away_from_the_start_is_not_asked_for_a_spool() {
    let bench = Bench::new().with_active(3).away().open().listing();

    assert_eq!(bench.times_asked(PROXY), 0);
    assert_eq!(bench.card().away, Some("Spoolman is away."));
}

#[test]
fn a_spool_spoolman_does_not_have_is_said_to_be_missing() {
    let bench = Bench::new().with_active(9).open();

    assert_eq!(
        bench.card().words.as_deref(),
        Some("Spool #9 is not in Spoolman.")
    );
}

#[test]
fn an_odd_field_loses_that_field_and_never_the_spool() {
    let mut bench = Bench::new();

    bench.spools = vec![
        json!({
            "id": 4, "remaining_weight": null,
            "filament": {"color_hex": "not a colour", "material": 7, "vendor": null}
        }),
        json!({"id": 5, "archived": true, "filament": {}}),
        json!({"filament": {}}),
    ];

    let bench = bench.open().listing();
    let rows = bench.rows("");

    assert_eq!(rows.len(), 2);

    let spool = rows[1].spool.clone().unwrap();

    assert_eq!(spool.title, "Spool #4");
    assert_eq!(spool.material, None);
    assert_eq!(spool.colours, Vec::<Colour>::new());
    assert_eq!(spool.left, None);
}

#[test]
fn every_word_searched_for_has_to_be_found_whatever_its_case_and_accents() {
    let bench = Bench::new().open().listing();

    assert_eq!(bench.found(""), [3, 7]);
    assert_eq!(bench.found("GALAXY pla"), [3]);
    assert_eq!(bench.found("rod"), [7]);
    assert_eq!(bench.found("red shelf"), [7]);
    assert_eq!(bench.found("black"), [3]);
    assert_eq!(bench.found("#7"), [7]);
    assert_eq!(bench.found("galaxy petg"), Vec::<i64>::new());
}

#[test]
fn the_active_spool_leads_the_list_and_is_marked() {
    let bench = Bench::new().with_active(7).open().listing();

    let rows = bench.rows("");

    assert_eq!(rows[0].spool, None);
    assert!(!rows[0].is_active);
    assert!(rows[1].is_active);
    assert_eq!(bench.found(""), [7, 3]);
}

#[test]
fn a_change_under_a_print_is_asked_about() {
    let bench = Bench::new().with_active(7).printing().open();

    let change: Action = choose(3).into();
    let take_away: Action = SpoolDeed::TakeAway.into();

    assert_eq!(
        bench.session.offer(&change).question().unwrap().title,
        "Change to Prusament Galaxy Black during this print?"
    );
    assert_eq!(
        bench.session.offer(&take_away).question().unwrap().yes,
        "No spool"
    );
}

#[test]
fn what_is_left_is_read_again_once_a_print_has_ended() {
    let mut bench = Bench::new().with_active(3).printing().open();

    let before = bench.times_asked(PROXY);

    bench.report(&json!({"print_stats": {"print_duration": 60.0}}));
    bench.report(&json!({"print_stats": {"state": "complete"}}));
    bench.session.tick(NOW + Duration::from_secs(10));
    bench.converse();

    assert_eq!(bench.times_asked(PROXY), before + 2);
}
