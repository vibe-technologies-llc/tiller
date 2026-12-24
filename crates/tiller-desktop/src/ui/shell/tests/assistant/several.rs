use std::net::Shutdown;

use super::*;

const OTHER: &str = "Printer 1";
const NOBODY: &str = "Printer 9";
const LONG_ENOUGH_TO_BE_LET_GO: Duration = Duration::from_secs(181);
const LONG_ENOUGH_TO_GIVE_UP: Duration = Duration::from_secs(5);

struct Two {
    first: Server,
    second: Server,
    bench: Bench,
    client: Client,
}

impl Two {
    fn open(cx: &mut TestAppContext, servers: (Server, Server), allowed: [Allowed; 2]) -> Self {
        let (first, second) = servers;

        let mut bench = Bench::open(cx, &[&first, &second]);

        bench.until("the first is read", |bench| bench.has_read_everything());
        bench.let_in(&first, allowed[0], true);
        bench.let_in(&second, allowed[1], true);

        let mut client = Client::come(&mut bench);

        assert_eq!(client.heard.recv().unwrap(), "welcome");

        client.say(&json!({"hello": {"client": "Tester"}}));

        Self {
            first,
            second,
            bench,
            client,
        }
    }

    fn equipped(cx: &mut TestAppContext, jobs: [&str; 2], allowed: [Allowed; 2]) -> Self {
        let servers = (Server::equipped(jobs[0]), Server::equipped(jobs[1]));

        Self::open(cx, servers, allowed)
    }

    fn call(&mut self, tool: &str, arguments: &Value) -> Value {
        self.client.call(&mut self.bench, tool, arguments)
    }

    fn propose(&mut self, tool: &str, printer: &str) -> u64 {
        let id = self.client.ask(tool, &json!({"printer": printer}));

        self.bench.until_asked();
        id
    }

    fn answer(&mut self) -> Value {
        self.client.answer(&mut self.bench)["reply"].clone()
    }

    fn acted(&self) -> [Vec<String>; 2] {
        [acted(&self.first), acted(&self.second)]
    }

    fn rename(&mut self, server_index: usize, name: &str) {
        let desk = self.bench.desk();
        let address = [&self.first, &self.second][server_index].address();

        self.bench
            .window
            .update(|_, cx| desk.update(cx, |desk, cx| desk.rename(&address, name, cx)));
        self.bench.settle();
    }

    fn show(&mut self, server_index: usize) {
        let desk = self.bench.desk();
        let address = [&self.first, &self.second][server_index].address();

        self.bench
            .window
            .update(|_, cx| desk.update(cx, |desk, cx| desk.show(address, cx)));
        self.bench.until("the printer shown is read", |bench| {
            bench.has_read_everything()
        });
    }

    fn follow(&mut self, server_index: usize) -> Entity<Connection> {
        let desk = self.bench.desk();
        let address = [&self.first, &self.second][server_index].address();

        self.bench.window.update(|_, cx| {
            desk.update(cx, |desk, cx| {
                let printer = desk.is_known(&address).unwrap().clone();

                desk.follow(&printer, cx).unwrap()
            })
        })
    }

    fn shown(&self) -> String {
        let desk = self.bench.desk();

        self.bench
            .window
            .read(|cx| desk.read(cx).shown().unwrap().name.clone())
    }

    fn asked_about(&self) -> Option<String> {
        let assistant = self.bench.assistant();

        self.bench.window.read(|cx| {
            assistant
                .read(cx)
                .asking()
                .map(|asking| asking.printer.clone())
        })
    }
}

fn words(reply: &Value) -> &str {
    reply["words"].as_str().unwrap()
}

#[gpui::test]
fn one_that_is_not_shown_is_read_whole_over_one_connection_and_let_go_later(
    cx: &mut TestAppContext,
) {
    let mut two = Two::equipped(cx, ["standby", "printing"], [Allowed::Reading; 2]);

    let of_the_other = json!({"printer": OTHER});
    let state = two.call("get_printer_state", &of_the_other);
    let macros = two.call("list_macros", &of_the_other);
    let totals = two.call("get_print_totals", &of_the_other);
    let shown = two.call("get_printer_state", &json!({}));

    assert_eq!(state["data"]["printer"], OTHER);
    assert_eq!(state["data"]["print"]["state"], "printing");
    assert_eq!(macros["data"]["macros"][0]["name"], "LOAD");
    assert_eq!(totals["data"]["printer"], OTHER);
    assert!(words(&totals).starts_with("Read from Printer 1 at "));
    assert_eq!(shown["data"]["printer"], PRINTER);
    assert_eq!(shown["data"]["print"]["state"], "standby");
    assert_eq!(two.shown(), PRINTER);
    assert_eq!((two.first.connections(), two.second.connections()), (1, 1));
    assert_eq!(two.second.heard("server.connection.identify"), 1);

    let subscribed = two.second.heard("printer.objects.subscribe");

    two.bench.wait(LONG_ENOUGH_TO_BE_LET_GO);
    two.bench.until("only the overview is read", |_| {
        two.second.heard("printer.objects.subscribe") == subscribed + 1
    });

    assert_eq!(two.second.connections(), 1);

    two.client.stream.shutdown(Shutdown::Both).unwrap();
    two.bench.until("nobody needs it any more", |_| {
        two.second.connections() == 0
    });

    assert_eq!(two.first.connections(), 1);
}

#[gpui::test]
fn every_reading_tool_says_which_printer_it_is_about(cx: &mut TestAppContext) {
    let mut two = Two::equipped(cx, ["standby"; 2], [Allowed::Reading; 2]);

    two.first.keep("gcodes/a.gcode", "; of the first\n");
    two.second.keep("gcodes/a.gcode", "; of the second\n");

    let calls = [
        ("get_printer_state", json!({})),
        ("get_temperatures", json!({})),
        ("read_console", json!({})),
        ("get_print_history", json!({})),
        ("get_print_totals", json!({})),
        ("list_files", json!({})),
        ("get_file_details", json!({"file": "a.gcode"})),
        ("read_file", json!({"file": "a.gcode"})),
        ("list_macros", json!({})),
        ("explain_gcode", json!({"gcode": "LOAD"})),
        ("search_gcode_reference", json!({"words": "home"})),
    ];

    for (tool, arguments) in calls {
        for (printer, own, foreign) in [
            (PRINTER, "of the first", "of the second"),
            (OTHER, "of the second", "of the first"),
        ] {
            let mut arguments = arguments.clone();

            arguments["printer"] = json!(printer);

            let reply = two.call(tool, &arguments);
            let text = reply.to_string();

            assert_eq!(reply["data"]["printer"], printer, "{tool}: {text}");
            assert!(!text.contains(foreign), "{tool}: {text}");
            assert!(tool != "read_file" || text.contains(own), "{text}");
        }
    }

    assert_eq!(two.acted(), [[""; 0]; 2]);
}

#[gpui::test]
fn a_question_about_another_printer_is_allowed_without_opening_it(cx: &mut TestAppContext) {
    let mut two = Two::equipped(cx, ["printing"; 2], [Allowed::Asking; 2]);

    two.propose("pause_print", OTHER);

    assert!(two.bench.shows("asked for Printer 1"));
    assert!(two.bench.shows("asked-for-another"));
    assert_eq!(two.bench.title(), "An assistant asks · Printer 1");

    two.bench.click("Allow");

    let done = two.answer();

    assert!(!is_refused(&done), "{done}");
    assert!(words(&done).contains(OTHER));
    assert_eq!(
        two.acted(),
        [vec![], vec!["printer.print.pause".to_owned()]]
    );
    assert_eq!(two.shown(), PRINTER);

    two.propose("pause_print", PRINTER);

    assert!(two.bench.shows("asked for Printer 0"));
    assert!(!two.bench.shows("asked-for-another"));
}

#[gpui::test]
fn opening_another_printer_leaves_the_question_with_the_one_it_is_about(cx: &mut TestAppContext) {
    let mut two = Two::equipped(cx, ["printing"; 2], [Allowed::Asking; 2]);

    two.propose("pause_print", OTHER);
    two.show(1);

    assert_eq!(two.asked_about().as_deref(), Some(OTHER));
    assert!(!two.bench.shows("asked-for-another"));

    two.bench.click("Allow");

    let done = two.answer();

    assert!(!is_refused(&done), "{done}");
    assert_eq!(
        two.acted(),
        [vec![], vec!["printer.print.pause".to_owned()]]
    );

    two.propose("pause_print", OTHER);
    two.show(0);

    assert!(two.bench.shows("asked-for-another"));

    two.bench.click("Allow");

    let done = two.answer();

    assert!(!is_refused(&done), "{done}");
    assert_eq!(two.acted()[1].len(), 2);
    assert_eq!(two.acted()[0], [""; 0]);
}

#[gpui::test]
fn a_question_lapses_with_its_own_printer_and_with_no_other(cx: &mut TestAppContext) {
    let mut two = Two::equipped(cx, ["printing"; 2], [Allowed::Asking; 2]);
    let ended = json!({"print_stats": {"state": "complete"}});

    two.propose("pause_print", OTHER);
    two.first.report(&ended);
    two.bench.until("the first has finished", |bench| {
        bench.title().contains("Printer 1") && bench.job_state() == Some("complete".to_owned())
    });

    assert_eq!(two.asked_about().as_deref(), Some(OTHER));

    two.second.report(&ended);
    two.bench
        .until("the question is gone", |bench| bench.is_asked().is_none());

    assert!(is_refused(&two.answer()));
    assert_eq!(two.acted(), [[""; 0]; 2]);
}

#[gpui::test]
fn a_question_ends_with_the_link_to_its_printer_and_nothing_is_sent_later(cx: &mut TestAppContext) {
    let mut two = Two::equipped(cx, ["printing"; 2], [Allowed::Asking; 2]);

    two.propose("cancel_print", OTHER);
    two.second.go_away();
    two.bench
        .until("the question is gone", |bench| bench.is_asked().is_none());

    assert!(is_refused(&two.answer()));

    let subscribed = two.second.heard("printer.objects.subscribe");

    two.second.come_back();
    two.bench.until("the second is back", |_| {
        two.second.heard("printer.objects.subscribe") > subscribed
    });

    assert_eq!(two.acted(), [[""; 0]; 2]);
}

#[gpui::test]
fn a_printer_at_nothing_is_one_that_does_not_exist_and_is_not_connected_to(
    cx: &mut TestAppContext,
) {
    let allowed = [Allowed::Asking, Allowed::Nothing];
    let mut two = Two::equipped(cx, ["printing"; 2], allowed);

    let listed = two.call("list_printers", &json!({}));

    assert!(listed.to_string().contains(PRINTER));
    assert!(!listed.to_string().contains(OTHER));

    let reading = [
        ("get_printer_state", json!({})),
        ("get_temperatures", json!({})),
        ("read_console", json!({})),
        ("get_print_history", json!({})),
        ("get_print_totals", json!({})),
        ("list_files", json!({})),
        ("get_file_details", json!({"file": "a.gcode"})),
        ("check_file", json!({"file": "a.gcode"})),
        ("read_file", json!({"file": "a.gcode"})),
        ("get_bed_mesh", json!({})),
        ("list_macros", json!({})),
        ("explain_gcode", json!({"gcode": "G28"})),
        ("search_gcode_reference", json!({"words": "home"})),
        ("emergency_stop", json!({})),
    ];
    let acting = acting()
        .into_iter()
        .map(|(tool, arguments, ..)| (tool, arguments));

    for (tool, arguments) in reading.into_iter().chain(acting) {
        let [hidden, missing] = [OTHER, NOBODY].map(|printer| {
            let mut arguments = arguments.clone();

            arguments["printer"] = json!(printer);
            two.call(tool, &arguments)
        });

        assert!(is_refused(&hidden), "{tool}");
        assert_eq!(hidden, missing, "{tool}");
        assert!(!hidden.to_string().contains(OTHER), "{tool}");
    }

    assert_eq!(two.second.heard_in_all(), 0);
    assert_eq!(two.second.connections(), 0);
    assert_eq!(two.first.heard("printer.emergency_stop"), 0);
}

#[gpui::test]
fn one_set_to_nothing_while_it_is_asked_about_is_let_go_at_once(cx: &mut TestAppContext) {
    let mut two = Two::equipped(cx, ["printing"; 2], [Allowed::Asking; 2]);

    two.propose("pause_print", OTHER);
    two.bench.let_in(&two.second, Allowed::Nothing, false);

    assert_eq!(two.bench.is_asked(), None);
    assert!(is_refused(&two.answer()));

    two.bench.until("the connection is let go", |_| {
        two.second.connections() == 0
    });

    assert_eq!(two.acted(), [[""; 0]; 2]);
}

#[gpui::test]
fn a_stop_goes_to_the_printer_it_names_past_every_limit(cx: &mut TestAppContext) {
    let mut two = Two::equipped(cx, ["printing"; 2], [Allowed::Asking, Allowed::Reading]);

    for _ in 0..121 {
        two.call("list_printers", &json!({"printer": 0}));
    }

    let refused = two.call("get_printer_state", &json!({"printer": OTHER}));

    assert!(words(&refused).starts_with("Too many calls"));

    let stopped = two.call(
        "emergency_stop",
        &json!({"printer": "printer 1", "reason": "smoke"}),
    );

    assert!(!is_refused(&stopped), "{stopped}");
    assert!(words(&stopped).contains(OTHER));
    assert_eq!(
        two.acted(),
        [vec![], vec!["printer.emergency_stop".to_owned()]]
    );
    assert_eq!(two.second.heard("printer.objects.subscribe"), 1);
}

#[gpui::test]
fn a_stop_that_names_nobody_we_know_stops_nobody_and_says_who_there_is(cx: &mut TestAppContext) {
    let mut two = Two::equipped(cx, ["printing"; 2], [Allowed::Reading; 2]);

    for arguments in [
        json!({}),
        json!({"printer": null}),
        json!({"printer": NOBODY}),
        json!({"printer": ""}),
        json!({"printer": 1}),
    ] {
        let reply = two.call("emergency_stop", &arguments);

        assert!(is_refused(&reply), "{arguments}");
        assert!(
            words(&reply).contains("Printer 0, Printer 1"),
            "{arguments}: {reply}"
        );
    }

    assert_eq!(two.acted(), [[""; 0]; 2]);

    two.bench.let_in(&two.first, Allowed::Nothing, false);

    let stopped = two.call("emergency_stop", &json!({}));

    assert!(!is_refused(&stopped));
    assert_eq!(
        two.acted(),
        [vec![], vec!["printer.emergency_stop".to_owned()]]
    );
}

#[gpui::test]
fn a_stop_for_one_out_of_reach_is_said_not_to_have_gone_and_is_not_sent_later(
    cx: &mut TestAppContext,
) {
    let mut two = Two::equipped(cx, ["printing"; 2], [Allowed::Reading; 2]);

    two.call("get_printer_state", &json!({"printer": OTHER}));
    two.second.go_away();

    let other = two.follow(1);

    two.bench.until("the second is missed", |bench| {
        bench
            .window
            .read(|cx| !matches!(other.read(cx).standing(), Standing::Connected(_)))
    });
    drop(other);

    let refused = two.call("emergency_stop", &json!({"printer": OTHER}));

    assert!(is_refused(&refused));
    assert!(
        words(&refused).starts_with("Printer 1 was not stopped."),
        "{refused}"
    );

    let subscribed = two.second.heard("printer.objects.subscribe");

    two.second.come_back();
    two.bench.until("the second is back", |_| {
        two.second.heard("printer.objects.subscribe") > subscribed
    });

    assert_eq!(two.acted(), [[""; 0]; 2]);
}

#[gpui::test]
fn printers_of_one_name_are_told_apart_by_numbers_and_by_address_for_the_person(
    cx: &mut TestAppContext,
) {
    let mut two = Two::equipped(cx, ["standby", "printing"], [Allowed::Asking; 2]);

    two.rename(1, "printer 0");

    let listed = two.call("list_printers", &json!({}));

    assert_eq!(listed["data"]["printers"][0]["name"], "Printer 0 (1)");
    assert_eq!(listed["data"]["printers"][1]["name"], "printer 0 (2)");
    assert!(!listed.to_string().contains("127.0.0.1"));

    for tool in ["get_printer_state", "pause_print", "emergency_stop"] {
        let reply = two.call(tool, &json!({"printer": PRINTER}));

        assert!(is_refused(&reply), "{tool}");
        assert!(
            words(&reply).contains("Printer 0 (1), printer 0 (2)"),
            "{tool}: {reply}"
        );
    }

    two.propose("pause_print", "Printer 0 (2)");

    assert_eq!(
        two.asked_about(),
        Some(format!("printer 0 (2) · {}", two.second.address()))
    );

    two.bench.click("Allow");

    let done = two.answer();

    assert!(!is_refused(&done), "{done}");
    assert_eq!(
        two.acted(),
        [vec![], vec!["printer.print.pause".to_owned()]]
    );

    two.bench.let_in(&two.first, Allowed::Nothing, false);

    let alone = two.call("list_printers", &json!({}));

    assert_eq!(alone["data"]["printers"][0]["name"], "printer 0");

    two.propose("pause_print", "printer 0");

    assert_eq!(
        two.asked_about(),
        Some(format!("printer 0 · {}", two.second.address()))
    );
}

#[gpui::test]
fn one_that_wants_a_key_is_told_as_that_and_the_secret_store_is_left_alone(
    cx: &mut TestAppContext,
) {
    let servers = (Server::equipped("standby"), Server::that_forces_logins());
    let folder = test_folder::that_outlives_the_app(cx);
    let vault = Pretend::default();

    fs::write(
        folder.path().join("desktop.toml"),
        format!(
            "version = 11\n[[printers]]\nname = \"{PRINTER}\"\naddress = \"{}\"\n\
             [[printers]]\nname = \"{OTHER}\"\naddress = \"{}\"\nhas_key = true\n\
             assistant = \"asking\"\n",
            servers.0.address(),
            servers.1.address()
        ),
    )
    .unwrap();
    cx.executor().allow_parking();
    cx.update(prepare);

    let mut bench = Bench::start(cx, folder, vault);

    bench.until("the first is read", |bench| bench.has_read_everything());
    bench.let_in(&servers.0, Allowed::Reading, false);

    let mut client = Client::come(&mut bench);

    client.heard.recv().unwrap();

    let of_the_other = json!({"printer": OTHER});
    let listed = client.call(&mut bench, "list_printers", &json!({}));

    assert!(
        listed["data"]["printers"][1]["state"]
            .as_str()
            .unwrap()
            .starts_with("Wants signing in")
    );

    for tool in ["get_printer_state", "list_files", "home", "emergency_stop"] {
        let reply = client.call(&mut bench, tool, &of_the_other);

        assert!(is_refused(&reply), "{tool}");
        assert!(
            words(&reply).contains("Printer 1 wants signing in") || tool == "emergency_stop",
            "{tool}: {reply}"
        );
    }

    assert_eq!(bench.vault.times_asked(), 0);
    assert!(!bench.shows("dialog"));
}

#[gpui::test]
fn one_whose_klipper_does_not_run_is_told_with_its_error_and_nothing_made_up(
    cx: &mut TestAppContext,
) {
    let servers = (
        Server::equipped("standby"),
        Server::start("error", "standby"),
    );
    let mut two = Two::open(cx, servers, [Allowed::Reading; 2]);

    let of_the_other = json!({"printer": OTHER});
    let state = two.call("get_printer_state", &of_the_other);
    let heat = two.call("get_temperatures", &of_the_other);

    assert_eq!(state["data"]["klipper"]["state"], "error");
    assert_eq!(state["data"]["klipper"]["message"], "Klipper says error");
    assert_eq!(state["data"]["head"], Value::Null);
    assert_eq!(state["data"]["heaters"], Value::Null);
    assert!(is_refused(&heat));
}

#[gpui::test]
fn one_that_never_answered_is_said_to_be_out_of_reach(cx: &mut TestAppContext) {
    let (first, mut second) = (Server::equipped("standby"), Server::equipped("standby"));

    second.go_away();

    let mut two = Two::open(cx, (first, second), [Allowed::Asking; 2]);

    for tool in ["get_printer_state", "home", "emergency_stop"] {
        two.client.ask(tool, &json!({"printer": OTHER}));
        two.bench.settle();
        two.bench.wait(LONG_ENOUGH_TO_GIVE_UP);

        let reply = two.answer();

        assert!(is_refused(&reply), "{tool}");
        assert!(
            words(&reply).contains("tiller has no connection to Printer 1"),
            "{tool}: {reply}"
        );
    }
}

#[gpui::test]
fn the_limits_hold_over_all_printers_together_and_the_record_names_them(cx: &mut TestAppContext) {
    let mut two = Two::equipped(cx, ["standby"; 2], [Allowed::Asking; 2]);

    two.propose("home", OTHER);

    let second = two.call("home", &json!({"printer": PRINTER}));

    assert!(words(&second).starts_with("Printer 0: Another question"));

    two.bench.click("No");

    let refused = two.answer();

    assert!(words(&refused).starts_with("Printer 1: The person said no"));

    two.propose("home", PRINTER);
    two.bench.click("No");
    two.answer();

    let third = two.call("home", &json!({"printer": OTHER}));

    assert!(words(&third).contains("A person has to begin"));

    let assistant = two.bench.assistant();
    let recorded: Vec<_> = two.bench.window.read(|cx| {
        assistant
            .read(cx)
            .record()
            .map(|entry| {
                (
                    entry.printer.clone().unwrap(),
                    entry.outcome.clone().unwrap(),
                )
            })
            .collect()
    });

    let expected = [
        (OTHER, "Refused by tiller"),
        (PRINTER, "You said no"),
        (PRINTER, "Refused by tiller"),
        (OTHER, "You said no"),
    ];

    assert_eq!(
        recorded,
        expected.map(|(printer, outcome)| (printer.to_owned(), outcome.to_owned()))
    );
}

#[gpui::test]
fn signing_out_ends_a_question_about_that_printer(cx: &mut TestAppContext) {
    let mut two = Two::equipped(cx, ["printing"; 2], [Allowed::Asking; 2]);

    let (desk, address) = (two.bench.desk(), two.first.address());

    two.propose("pause_print", PRINTER);
    two.bench
        .window
        .update(|_, cx| desk.update(cx, |desk, cx| desk.sign_out(&address, cx)));
    two.bench
        .until("the question is gone", |bench| bench.is_asked().is_none());

    assert!(is_refused(&two.answer()));
    assert_eq!(two.acted()[1], [""; 0]);
    assert!(!two.acted()[0].contains(&"printer.print.pause".to_owned()));
}
