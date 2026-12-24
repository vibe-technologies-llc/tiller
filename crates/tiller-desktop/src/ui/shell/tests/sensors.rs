use gpui::{TestAppContext, px, size};
use serde_json::json;

use super::{Bench, server::Server};

const HUMIDITY: &str = "sensor Box · humidity";
const HUMIDITY_LINE: &str = "trace Box · humidity";
const TEMPERATURE: &str = "sensor Box · temperature";

#[gpui::test]
fn a_sensor_beside_klipper_has_rows_among_the_temperatures(cx: &mut TestAppContext) {
    let server = Server::with_sensors("standby");
    let mut bench = Bench::live(cx, &server);

    bench.window.simulate_resize(size(px(1280.0), px(2400.0)));
    bench.until("the sensor is listed", |bench| {
        bench.shows(HUMIDITY) && bench.shows(TEMPERATURE)
    });

    assert!(bench.shows(HUMIDITY_LINE));

    server.tell(
        "notify_sensor_update",
        &json!([{"box": {"temperature": 32.0}}]),
    );
    bench.until("a silent value keeps its row", |bench| {
        bench.shows(HUMIDITY)
    });
}

#[gpui::test]
fn a_server_without_sensors_has_no_row_for_one(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::live(cx, &server);

    assert!(bench.shows("card Temperatures"));
    assert!(!bench.shows(HUMIDITY));
}
