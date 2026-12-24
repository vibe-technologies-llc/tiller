use super::*;

fn payloads(template: &str) -> Option<(String, String)> {
    let sent = |to| payload_that_switches(template, to);

    Some((sent(Switch::On)?, sent(Switch::Off)?))
}

#[test]
fn what_switches_a_device_is_worked_out_for_both_commands() {
    for (template, on, off) in [
        ("{command}", "on", "off"),
        ("\n{command}\n", "on", "off"),
        ("{ command|upper }", "ON", "OFF"),
        ("{command.upper()}", "ON", "OFF"),
        (
            "\n{% if command == \"on\" %}\nTURN_ON\n{% else %}\nTURN_OFF\n{% endif %}",
            "TURN_ON",
            "TURN_OFF",
        ),
        (
            "{%- if command != 'off' -%} 1 {%- elif command == 'off' -%} 0 {%- endif -%}",
            "1",
            "0",
        ),
        ("{'yes' if command == 'on' else 'no'}", "yes", "no"),
        (
            r#"{'{"state": "' + command|upper + '"}'}"#,
            r#"{"state": "ON"}"#,
            r#"{"state": "OFF"}"#,
        ),
        (
            "{% set to = command|upper %}POWER={to}",
            "POWER=ON",
            "POWER=OFF",
        ),
    ] {
        assert_eq!(
            payloads(template),
            Some((on.to_owned(), off.to_owned())),
            "{template}"
        );
    }
}

#[test]
fn a_payload_that_needs_more_than_that_is_not_guessed() {
    for template in [
        "{% set sent = {\"POWER\": \"\"} %}\n{% do sent.update({\"POWER\": command}) %}\n{sent|tojson}",
        "{command|replace('o', 'a')}",
        "{command",
        "{% if command == 'on' %}ON",
        "{% for x in command %}{x}{% endfor %}",
        "{# told #}on",
        "{state}",
        "{command if command else 'off'}",
        "{'a\\'b'}",
        "{payload}",
    ] {
        assert_eq!(payloads(template), None, "{template}");
    }
}

#[test]
fn a_fixed_text_is_what_it_says() {
    assert_eq!(fixed_text("?"), Some("?".to_owned()));
    assert_eq!(fixed_text(" {'{}'} "), Some("{}".to_owned()));
    assert_eq!(fixed_text("{command}"), None);
}

#[test]
fn the_place_of_the_state_is_read_out_of_its_template() {
    for (template, path) in [
        ("{payload}", None),
        ("{payload|lower}", None),
        (
            "{% set resp = payload|fromjson %}\n{resp[\"POWER\"]}",
            Some("POWER"),
        ),
        (
            "{% set resp = payload|fromjson %}{resp.relay[0][\"state\"]|lower}",
            Some("relay.0.state"),
        ),
        ("{(payload|fromjson)['a'].b}", Some("a.b")),
        (
            "{% if response_count == 1 and last_request.startswith(\"power_\") %}\ndiscard\n\
             {% else %}\n{payload|lower}\n{% endif %}",
            None,
        ),
    ] {
        assert_eq!(
            where_the_state_is(template),
            Some(Reading {
                path: path.map(str::to_owned),
                scale: 1.0
            }),
            "{template}"
        );
    }

    for template in [
        "{% set resp = payload|fromjson %}{% if resp[\"output\"] %}on{% else %}off{% endif %}",
        "{% if response_count == 2 %}discard{% else %}{payload}{% endif %}",
        "{'on' if payload == '1' else 'off'}",
        "{payload|fromjson}",
        "{payload|lower|fromjson}",
        "{payload['a']}",
        "{(payload|fromjson)['a.b']}",
        "{payload}{payload}",
        "state {payload}",
        "on",
        "{payload|float}",
    ] {
        assert_eq!(where_the_state_is(template), None, "{template}");
    }
}

#[test]
fn what_a_sensor_measures_is_read_out_of_its_template_one_by_one() {
    let measured = measurements_in(
        "{% set notification = payload|fromjson %}\n\
         {% set energy = notification[\"aenergy\"] %}\n\
         {% set most = [1, 2]|max %}\n\
         {set_result(\"power\", notification[\"apower\"]|float)}\n\
         {set_result(\"energy\", energy[\"by_minute\"][0]|float * 0.5)}\n\
         {set_result(\"volts\", (energy.volts|float) / 4)}\n\
         {set_result(\"rounded\", energy[\"total\"]|round(2))}\n\
         {set_result(\"most\", most)}\n\
         {set_result(\"sum\", energy[\"a\"] + energy[\"b\"])}\n\
         {% do set_result(\"half\", 0.5 * energy[\"a\"]) %}",
    )
    .unwrap();

    let read = measured
        .iter()
        .map(|measurement| {
            let reading = measurement.reading.as_ref();

            (
                measurement.parameter.as_str(),
                reading.map(|reading| (reading.path.as_deref().unwrap_or("-"), reading.scale)),
            )
        })
        .collect::<Vec<_>>();

    assert_eq!(
        read,
        [
            ("power", Some(("apower", 1.0))),
            ("energy", Some(("aenergy.by_minute.0", 0.5))),
            ("volts", Some(("aenergy.volts", 0.25))),
            ("rounded", None),
            ("most", None),
            ("sum", None),
            ("half", Some(("aenergy.a", 0.5))),
        ]
    );
}

#[test]
fn a_payload_that_is_the_number_needs_no_path() {
    let measured = measurements_in("{set_result('degrees', payload|float)}").unwrap();

    assert_eq!(
        measured,
        [Measurement {
            parameter: "degrees".to_owned(),
            reading: Some(Reading {
                path: None,
                scale: 1.0
            })
        }]
    );
}

#[test]
fn a_sensors_template_with_conditions_of_its_own_is_not_followed_halfway() {
    for template in [
        "{% if payload == '1' %}{set_result('a', payload|float)}{% endif %}",
        "{% for x in payload|fromjson %}{set_result('a', x)}{% endfor %}",
        "{payload}",
        "",
    ] {
        assert_eq!(measurements_in(template), None, "{template}");
    }
}
