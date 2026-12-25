use std::{net::SocketAddr, sync::Arc, time::Duration};

use axum::{
    Router,
    extract::State,
    http::{HeaderMap, StatusCode, header::AUTHORIZATION},
    routing::get,
};
use parking_lot::Mutex;
use serde_json::{Value, json};
use tiller_config::{Config, SensorSection};
use tiller_machine::Machine;
use tiller_server::{Host, Limits, WayOut};
use tiller_sim::Arrival;
use tokio::{
    net::TcpListener,
    time::{sleep, timeout},
};
use tokio_rustls::rustls::RootCertStore;

use crate::printer::{
    bench::{Bench, Client, PATIENCE},
    host::Computer,
};

const UPDATE: &str = "notify_sensor_update";
const TOKEN: &str = "let-the-reader-in";

#[derive(Default)]
struct Said {
    answer: Option<Value>,
    authorization: Option<String>,
}

#[derive(Clone)]
pub struct PretendSensor {
    address: SocketAddr,
    said: Arc<Mutex<Said>>,
}

impl PretendSensor {
    pub async fn start(answer: Value) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let sensor = Self {
            address: listener.local_addr().unwrap(),
            said: Arc::new(Mutex::new(Said {
                answer: Some(answer),
                authorization: None,
            })),
        };

        let router = Router::new()
            .route("/state", get(answer_with))
            .with_state(sensor.said.clone());

        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

        sensor
    }

    pub fn says(&self, answer: Option<Value>) {
        self.said.lock().answer = answer;
    }

    pub fn url(&self) -> String {
        format!("http://{}/state", self.address)
    }

    fn section(&self) -> SensorSection {
        serde_json::from_value(json!({
            "type": "http",
            "name": "The chamber",
            "url": self.url(),
            "token": TOKEN,
            "poll_interval": 1,
            "sensor_store_size": 5,
            "parameters": {
                "temperature": {"path": "bme.0.t", "units": "°C"},
                "humidity": {"path": "bme.0.h", "units": "%", "scale": 0.1}
            }
        }))
        .unwrap()
    }
}

async fn answer_with(
    State(said): State<Arc<Mutex<Said>>>,
    headers: HeaderMap,
) -> Result<String, StatusCode> {
    let mut said = said.lock();

    said.authorization = headers
        .get(AUTHORIZATION)
        .map(|sent| sent.to_str().unwrap().to_owned());

    said.answer
        .as_ref()
        .map(ToString::to_string)
        .ok_or(StatusCode::BAD_GATEWAY)
}

fn quick() -> Limits {
    Limits {
        sensor_every: Duration::from_millis(10),
        sensor_poll_at_most: Some(Duration::from_millis(20)),
        ..Limits::default()
    }
}

pub fn within_reach(host: Host) -> Host {
    host.with_way_out(WayOut::Only {
        address: "127.0.0.1:9".parse().unwrap(),
        authorities: Arc::new(RootCertStore::empty()),
    })
}

async fn bench(host: Host, configure: impl FnOnce(&mut Config)) -> Bench {
    let folder = tempfile::tempdir().unwrap();

    Bench::start_in(folder, host, configure, Arrival::Ready, quick()).await
}

async fn bench_with(sensor: &PretendSensor) -> Bench {
    bench(within_reach(Host::new(Machine::absent())), |config| {
        config.sensor.insert("chamber".to_owned(), sensor.section());
    })
    .await
}

async fn hears_of_the_chamber(client: &mut Client, values: Value) {
    let heard = timeout(PATIENCE, async {
        while client.hears(UPDATE).await != json!([{"chamber": values}]) {}
    });

    assert!(heard.await.is_ok(), "{values} was never told");
}

#[tokio::test]
async fn an_address_gives_values_and_a_curve_as_mainsail_reads_them() {
    let sensor = PretendSensor::start(json!({"bme": [{"t": 41.3, "h": "285"}]})).await;
    let bench = bench_with(&sensor).await;
    let mut client = bench.connect().await;

    let first = json!({"temperature": 41.3, "humidity": 28.5});

    timeout(PATIENCE, async {
        while client
            .ask("server.sensors.info", json!({"sensor": "chamber"}))
            .await
            .unwrap()["values"]
            != first
        {
            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();

    sensor.says(Some(json!({"bme": [{"t": 42, "h": 280}]})));
    hears_of_the_chamber(&mut client, json!({"temperature": 42.0, "humidity": 28.0})).await;
    sleep(Duration::from_millis(100)).await;

    let (status, list) = bench.get("/server/sensors/list?extended=true").await;
    let plain = client.ask("server.sensors.list", json!({})).await.unwrap();
    let curves = client
        .ask("server.sensors.measurements", json!({"sensor": "chamber"}))
        .await
        .unwrap();
    let every_curve = bench.get("/server/sensors/measurements").await.1;
    let info = client.ask("server.info", json!({})).await.unwrap();
    let config = client.ask("server.config", json!({})).await.unwrap();

    assert_eq!(status, 200);
    assert_eq!(
        list["result"],
        json!({"sensors": {"chamber": {
            "id": "chamber",
            "friendly_name": "The chamber",
            "type": "http",
            "values": {"temperature": 42.0, "humidity": 28.0},
            "parameter_info": [
                {"name": "humidity", "units": "%"},
                {"name": "temperature", "units": "°C"}
            ],
            "history_fields": []
        }}})
    );
    assert_eq!(plain["sensors"]["chamber"]["parameter_info"], Value::Null);
    assert_eq!(
        curves,
        json!({"chamber": {"temperature": vec![42.0; 5], "humidity": vec![28.0; 5]}})
    );
    assert_eq!(every_curve["result"], curves);
    assert!(
        info["components"]
            .as_array()
            .unwrap()
            .contains(&json!("sensor"))
    );
    assert_eq!(
        config["config"]["sensor chamber"]["parameter_temperature"]["units"],
        "°C"
    );
    assert_eq!(
        sensor.said.lock().authorization.as_deref(),
        Some(format!("Bearer {TOKEN}").as_str())
    );
    assert!(!config.to_string().contains(TOKEN));
}

#[tokio::test]
async fn a_sensor_that_falls_silent_says_so_and_speaks_again() {
    let sensor = PretendSensor::start(json!({"bme": [{"t": 41.3}]})).await;
    let bench = bench_with(&sensor).await;
    let mut client = bench.connect().await;

    let warnings = async |client: &mut Client| {
        client.ask("server.info", json!({})).await.unwrap()["warnings"].clone()
    };

    timeout(PATIENCE, async {
        while warnings(&mut client).await.as_array().unwrap().is_empty() {
            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();

    assert_eq!(
        warnings(&mut client).await,
        json!([
            "Sensor 'chamber' gives no value for 'humidity': its answer has nothing at `bme.0.h`"
        ])
    );

    sensor.says(None);
    hears_of_the_chamber(&mut client, json!({})).await;

    assert_eq!(
        warnings(&mut client).await,
        json!([
            "Sensor 'chamber' gives no value for 'humidity': it answered 502 Bad Gateway",
            "Sensor 'chamber' gives no value for 'temperature': it answered 502 Bad Gateway"
        ])
    );

    sensor.says(Some(json!({"bme": [{"t": 40, "h": 300}]})));
    hears_of_the_chamber(&mut client, json!({"temperature": 40.0, "humidity": 30.0})).await;

    assert_eq!(warnings(&mut client).await, json!([]));
}

#[tokio::test]
async fn a_file_of_this_computer_is_a_sensor_too() {
    let (computer, host) = Computer::build(false);

    computer.write("sys/class/hwmon/hwmon4/name", "sht3x\n");
    computer.write("sys/class/hwmon/hwmon4/temp1_input", "23437\n");

    let section = serde_json::from_value(json!({
        "type": "file",
        "parameters": {
            "temperature": {
                "file": "/sys/class/hwmon/sht3x/temp1_input",
                "scale": 0.001,
                "units": "°C"
            }
        }
    }))
    .unwrap();

    let bench = bench(host, |config| {
        config.sensor.insert("cabinet".to_owned(), section);
    })
    .await;
    let mut client = bench.connect().await;

    timeout(PATIENCE, async {
        while client
            .ask("server.sensors.info", json!({"sensor": "cabinet"}))
            .await
            .unwrap()["values"]
            != json!({"temperature": 23.437})
        {
            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();

    assert_eq!(
        client
            .ask("server.sensors.info", json!({"sensor": "attic"}))
            .await,
        Err((400, "No valid sensor named attic".to_owned()))
    );
}

#[tokio::test]
async fn without_a_sensor_the_calls_are_not_there() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    for method in ["list", "info", "measurements"] {
        let refusal = client
            .ask(&format!("server.sensors.{method}"), json!({"sensor": "x"}))
            .await;

        assert_eq!(refusal, Err((-32601, "Method not found".to_owned())));
    }

    let info = client.ask("server.info", json!({})).await.unwrap();

    assert!(
        !info["components"]
            .as_array()
            .unwrap()
            .contains(&json!("sensor"))
    );
}
