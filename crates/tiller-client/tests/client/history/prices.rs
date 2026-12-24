use tiller_client::{PriceChange, PriceForm, SessionError};

use super::*;

const NAMESPACE: &str = "tiller_prices";
const COST: &str = "Cost, at today's price";
const GET: &str = "server.database.get_item";

impl Bench {
    pub fn answer_of_the_database(&mut self, method: &str, asked: &Value) -> Value {
        let missing = json!({"error": {"code": -32601, "message": "Not found"}});

        if method == GET && asked["namespace"] != NAMESPACE {
            return missing;
        }

        assert_eq!(asked["namespace"], NAMESPACE);

        let pointer = asked["key"].as_array().map(|parts| {
            parts
                .iter()
                .map(|part| part.as_str().unwrap())
                .collect::<Vec<_>>()
        });

        let value = match (method, pointer) {
            (GET, None) if self.prices.is_null() => return missing,
            (GET, None) => self.prices.clone(),

            ("server.database.post_item", Some(parts)) => {
                let place = parts
                    .iter()
                    .fold(&mut self.prices, |place, part| &mut place[*part]);

                *place = asked["value"].clone();
                place.clone()
            }

            ("server.database.delete_item", Some(parts)) => {
                let (last, above) = parts.split_last().unwrap();
                let above = above
                    .iter()
                    .fold(&mut self.prices, |place, part| &mut place[*part]);

                match above.as_object_mut().and_then(|above| above.remove(*last)) {
                    Some(removed) => removed,
                    None => return missing,
                }
            }

            other => panic!("nobody asks for {other:?}"),
        };

        json!({"result": {"namespace": NAMESPACE, "key": asked["key"], "value": value}})
    }

    fn form(&self) -> PriceForm {
        assert_eq!(PriceForm::why_not(&self.session), None);

        PriceForm::of(&self.session)
    }

    fn change(&mut self, changes: &[PriceChange]) {
        let tickets: Vec<_> = changes
            .iter()
            .map(|change| self.session.change_prices(change).unwrap())
            .collect();

        self.converse();

        assert!(
            tickets
                .iter()
                .all(|ticket| matches!(ticket.outcome(), Some(Ok(_))))
        );
    }

    fn priced(newest_first: Vec<Value>, prices: &[(&str, f64)]) -> Self {
        let mut bench = Self::new(newest_first);

        bench.prices = json!({"currency": {"sign": "€"}, "filament": {}});

        for (material, price) in prices {
            bench.prices["filament"][*material] = json!({"per_kilogram": price});
        }

        bench.connect();
        bench.reach(Reach::everything());
        bench
    }

    fn cost(&self, id: &str) -> Option<String> {
        fact(&self.about(id), "Filament", COST)
    }

    fn times_prices_were_read(&self) -> usize {
        self.asked
            .iter()
            .filter(|request| {
                let asked = serde_json::to_value(request).unwrap();

                request.method == GET && asked["params"]["namespace"] == NAMESPACE
            })
            .count()
    }

    fn tell_of_new_prices(&mut self, times: usize) {
        let told = json!({
            "jsonrpc": "2.0",
            "method": "notify_tiller_settings_changed",
            "params": [{"namespace": NAMESPACE}]
        });

        for _ in 0..times {
            self.session.received(NOW, &told.to_string()).unwrap();
        }
    }
}

fn typed(form: &mut PriceForm, material: &str, text: &str) {
    let index = form
        .materials()
        .position(|known| known == material)
        .unwrap();

    form.type_price(index, text.to_owned());
}

fn made_of(id: &str, hours_ago: f64, metadata: &Value) -> Value {
    with(
        a_print(id, MIDNIGHT_IN_WARSAW - hours_ago * HOUR, 1.0, 10.0),
        &json!({"metadata": metadata}),
    )
}

fn of_two(id: &str, hours_ago: f64) -> Value {
    made_of(
        id,
        hours_ago,
        &json!({
            "filament_total": 10_000.0,
            "filament_weight_total": 100.0,
            "filament_type": "PLA;PETG",
            "filament_weights": [75.0, 25.0]
        }),
    )
}

fn everything_said(bench: &Bench) -> String {
    format!(
        "{:?} {:?} {:?}",
        bench.about("cube"),
        bench.statistics(Span::Month),
        bench.row("cube")
    )
}

#[test]
fn nothing_is_said_of_money_until_there_is_a_price_and_a_currency() {
    let mut bench = Bench::read(vec![a_print("cube", MIDNIGHT_IN_WARSAW, 1.0, 10.0)]);
    let says_nothing = |bench: &Bench| {
        let said = everything_said(bench).to_lowercase();

        assert!(!said.contains("cost"), "{said}");
        assert!(!said.contains("price"), "{said}");
        assert!(!said.contains('€'), "{said}");
    };

    says_nothing(&bench);

    for kept in [
        json!({"currency": {"sign": "€"}}),
        json!({"filament": {"PLA": {"per_kilogram": 20.0}}}),
        json!("a string"),
    ] {
        bench.prices = kept;
        bench.session.read_prices();
        bench.converse();
        says_nothing(&bench);
    }
}

#[test]
fn a_price_typed_in_one_app_gives_the_cost_of_a_print_and_of_a_span_in_the_other() {
    let prints = vec![
        a_print("cube", MIDNIGHT_IN_WARSAW, 1.0, 10.0),
        with(
            a_print("half", MIDNIGHT_IN_WARSAW - DAY, 0.5, 5.0),
            &json!({"status": "cancelled"}),
        ),
    ];
    let mut one = Bench::read(prints.clone());
    let mut other = Bench::read(prints);
    let mut form = one.form();

    form.type_sign("€".to_owned());
    typed(&mut form, "PLA", "24,90");
    one.change(&form.enter().unwrap());

    assert_eq!(one.cost("cube").unwrap(), "0.75 €");
    assert_eq!(other.cost("cube"), None);

    other.prices = one.prices.clone();
    other.session.read_prices();
    other.converse();

    assert_eq!(other.cost("cube").unwrap(), "0.75 €");
    assert_eq!(other.cost("half").unwrap(), "0.37 €");
    assert_eq!(
        figure(&other.statistics(Span::Month), "Cost"),
        ("1.12 €".to_owned(), "At today's prices".to_owned())
    );
    assert_eq!(
        other.statistics(Span::Month).materials[0].note,
        "45.0 g, 1.12 €, 2 prints"
    );
    assert_eq!(other.statistics(Span::Month), one.statistics(Span::Month));
}

#[test]
fn a_price_holds_however_the_slicer_writes_the_material_and_for_no_other_one() {
    let of = |id, kind: &str| {
        made_of(
            id,
            1.0,
            &json!({
                "filament_total": 10_000.0,
                "filament_weight_total": 100.0,
                "filament_type": kind
            }),
        )
    };
    let bench = Bench::priced(
        vec![
            of("small", "pla"),
            of("twice", "PLA;pla"),
            of("fibre", "PLA-CF"),
            of("untold", ""),
        ],
        &[("Pla", 20.0)],
    );

    assert_eq!(bench.cost("small").unwrap(), "2.00 €");
    assert_eq!(bench.cost("twice").unwrap(), "2.00 €");
    assert_eq!(bench.cost("fibre").unwrap(), "–");
    assert_eq!(bench.cost("untold").unwrap(), "–");
    assert_eq!(
        fact(&bench.about("fibre"), "Filament", "No price for").unwrap(),
        "PLA-CF"
    );
    assert_eq!(
        fact(&bench.about("untold"), "Filament", "No price for"),
        None
    );
    assert_eq!(
        figure(&bench.statistics(Span::Month), "Cost"),
        (
            "≥ 4.00 €".to_owned(),
            "At least: 2 of 4 prints are priced".to_owned()
        )
    );
}

#[test]
fn several_materials_are_shared_out_as_the_slicer_tells_or_said_to_cost_at_least_so_much() {
    let cancelled = with(of_two("cancelled", 2.0), &json!({"status": "cancelled"}));
    let untold = made_of(
        "untold",
        3.0,
        &json!({
            "filament_total": 10_000.0,
            "filament_weight_total": 100.0,
            "filament_type": "PLA;PETG"
        }),
    );

    let prints = vec![of_two("finished", 1.0), cancelled, untold];

    let both = Bench::priced(prints.clone(), &[("PLA", 20.0), ("PETG", 40.0)]);
    let same = Bench::priced(prints.clone(), &[("PLA", 20.0), ("PETG", 20.0)]);
    let one = Bench::priced(prints, &[("PLA", 20.0)]);
    let costs =
        |bench: &Bench| ["finished", "cancelled", "untold"].map(|id| bench.cost(id).unwrap());

    assert_eq!(
        costs(&both),
        ["2.50 €", "At least 2.00 €", "At least 2.00 €"]
    );
    assert_eq!(costs(&same), ["2.00 €", "2.00 €", "2.00 €"]);
    assert_eq!(costs(&one), ["At least 1.50 €", "–", "–"]);

    let sums = both.statistics(Span::Month);

    assert_eq!(
        figure(&sums, "Cost"),
        (
            "≥ 6.50 €".to_owned(),
            "At least: 1 of 3 prints are priced".to_owned()
        )
    );
    assert!(sums.notes.last().unwrap().contains("2 prints used"));
    assert!(
        one.statistics(Span::Month)
            .notes
            .iter()
            .any(|note| note.ends_with("for want of a price: PETG."))
    );
}

#[test]
fn a_cost_by_a_weight_that_was_worked_out_is_about_so_much() {
    let bench = Bench::priced(
        vec![
            made_of("by-density", 1.0, &json!({"filament_type": "PETG"})),
            with(
                a_print("nothing", MIDNIGHT_IN_WARSAW, 0.0, 0.0),
                &json!({"metadata": {}}),
            ),
        ],
        &[("PETG", 100.0)],
    );

    assert_eq!(bench.cost("by-density").unwrap(), "≈ 3.05 €");
    assert_eq!(bench.cost("nothing").unwrap(), "0.00 €");
    assert_eq!(figure(&bench.statistics(Span::Month), "Cost").0, "≈ 3.05 €");
}

#[test]
fn only_what_was_changed_is_written_so_two_people_do_not_undo_each_other() {
    let mut bench = Bench::priced(vec![of_two("both", 1.0)], &[("PLA", 20.0), ("PETG", 30.0)]);

    let mut form = bench.form();

    bench.prices["filament"]["PLA"] = json!({"per_kilogram": 21.0, "from_a_newer_app": true});
    typed(&mut form, "PETG", "35");
    bench.change(&form.enter().unwrap());

    assert_eq!(
        bench.prices["filament"],
        json!({
            "PLA": {"per_kilogram": 21.0, "from_a_newer_app": true},
            "PETG": {"per_kilogram": 35.0}
        })
    );
    assert_eq!(bench.cost("both").unwrap(), "2.45 €");

    let mut form = bench.form();

    typed(&mut form, "PLA", "22");
    bench.change(&form.enter().unwrap());

    assert_eq!(
        bench.prices["filament"]["PLA"],
        json!({"per_kilogram": 22.0, "from_a_newer_app": true})
    );
}

#[test]
fn a_price_is_taken_away_by_emptying_its_field_also_when_somebody_else_was_faster() {
    let mut bench = Bench::priced(vec![of_two("both", 1.0)], &[("PLA", 20.0), ("PETG", 30.0)]);

    let mut form = bench.form();

    typed(&mut form, "PLA", " ");
    typed(&mut form, "PETG", "");
    bench.prices["filament"]
        .as_object_mut()
        .unwrap()
        .remove("PLA");
    bench.change(&form.enter().unwrap());

    assert_eq!(bench.prices["filament"], json!({}));
    assert_eq!(bench.cost("both"), None);
    assert_eq!(bench.form().sign(), "€");
}

#[test]
fn what_is_typed_wrongly_is_told_at_its_field_and_nothing_is_written() {
    let bench = Bench::read(vec![of_two("both", 1.0)]);
    let mut form = bench.form();

    assert_eq!(form.materials().collect::<Vec<_>>(), ["PETG", "PLA"]);
    assert_eq!(form.enter(), Some(Vec::new()));

    typed(&mut form, "PLA", "-3");

    assert_eq!(form.price_problem(1), None);
    assert_eq!(form.enter(), None);
    assert_eq!(form.price_problem(1).unwrap(), "At least 0");
    assert_eq!(form.price_problem(0), None);
    assert_eq!(form.sign_problem().unwrap(), "Type one, like € or PLN");

    typed(&mut form, "PLA", "3");
    form.type_sign("5".to_owned());

    assert_eq!(form.price_problem(1), None);
    assert_eq!(form.enter(), None);
    assert_eq!(form.sign_problem().unwrap(), "Without digits");
}

#[test]
fn an_amount_is_written_in_the_way_that_was_chosen_by_its_example() {
    let mut bench = Bench::read(vec![a_print("cube", MIDNIGHT_IN_WARSAW, 1.0, 10.0)]);

    let mut form = bench.form();

    assert_eq!(form.styles(), Vec::<String>::new());

    form.type_sign("$".to_owned());

    assert_eq!(form.styles(), ["1.50 $", "$1.50", "2 $", "$2"]);

    typed(&mut form, "PLA", "50");
    form.choose_style(1);
    bench.change(&form.enter().unwrap());

    assert_eq!(bench.cost("cube").unwrap(), "$1.50");
    assert_eq!(bench.form().style(), 1);
    assert_eq!(bench.form().enter(), Some(Vec::new()));

    let mut form = bench.form();

    form.choose_style(2);
    bench.change(&form.enter().unwrap());

    assert_eq!(bench.cost("cube").unwrap(), "2 $");
}

#[test]
fn prices_are_read_once_the_history_is_wanted_and_again_after_a_new_connection() {
    let mut bench = Bench::live(vec![a_print("cube", MIDNIGHT_IN_WARSAW, 1.0, 10.0)]);

    bench.session.read_prices();
    bench.converse();

    assert_eq!(bench.times_prices_were_read(), 0);

    bench.reach(Reach::newest(1));

    assert_eq!(bench.times_prices_were_read(), 1);

    bench.prices = json!({
        "currency": {"sign": "€"},
        "filament": {"PLA": {"per_kilogram": 20.0}}
    });
    bench.connect();

    assert_eq!(bench.times_prices_were_read(), 2);
    assert_eq!(bench.cost("cube").unwrap(), "0.60 €");

    bench.session.closed();

    assert_eq!(bench.cost("cube").unwrap(), "0.60 €");
}

#[test]
fn an_answer_older_than_a_change_is_not_shown() {
    let mut bench = Bench::priced(
        vec![a_print("cube", MIDNIGHT_IN_WARSAW, 1.0, 10.0)],
        &[("PLA", 20.0)],
    );

    let mut form = bench.form();

    typed(&mut form, "PLA", "40");

    let changes = form.enter().unwrap();
    let answer = |id: &Value, result: &Value| {
        json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
    };

    bench.session.read_prices();

    let old: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();

    bench.session.change_prices(&changes[0]).unwrap();

    let write: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();
    let old_prices = json!({"namespace": NAMESPACE, "key": null, "value": bench.prices});

    bench.prices["filament"]["PLA"]["per_kilogram"] = json!(40.0);
    bench
        .session
        .received(NOW, &answer(&write["id"], &json!({})))
        .unwrap();
    bench
        .session
        .received(NOW, &answer(&old["id"], &old_prices))
        .unwrap();

    assert_eq!(bench.cost("cube").unwrap(), "0.60 €");

    bench.converse();

    assert_eq!(bench.cost("cube").unwrap(), "1.20 €");
}

#[test]
fn prices_are_asked_for_only_where_they_can_be_read_and_kept() {
    let mut bench = Bench::live(vec![made_of("cube", 1.0, &json!({}))]);
    let why_not = |bench: &Bench| PriceForm::why_not(&bench.session);

    assert_eq!(why_not(&bench).unwrap(), "Still reading the printer");

    bench.reach(Reach::everything());

    assert_eq!(why_not(&bench).unwrap(), "No slicer told what was printed");

    bench.session.closed();

    let change = PriceChange::NoPrice {
        material: "PLA".to_owned(),
    };

    assert!(matches!(
        bench.session.change_prices(&change),
        Err(SessionError::NotConnected)
    ));
}

#[test]
fn a_change_of_prices_that_is_told_is_read_once_prices_are_wanted() {
    let mut bench = Bench::new(Vec::new());

    bench.session = Session::new(SessionOptions {
        reads_the_settings: true,
        ..SessionOptions::new("test", "1", ClientKind::Other)
    });
    bench.connect();
    bench.tell_of_new_prices(1);
    bench.converse();

    assert_eq!(bench.times_prices_were_read(), 0);

    bench.reach(Reach::everything());

    assert_eq!(bench.times_prices_were_read(), 1);

    bench.tell_of_new_prices(5);
    bench.converse();

    assert_eq!(bench.times_prices_were_read(), 3);
}
