use std::{
    fmt::Write as _,
    sync::{Arc, LazyLock},
    time::Duration,
};

use tiller_protocol::calls::server::ClientKind;

use super::{
    Colouring, DecodedFile, Viewer, ViewerBlank, ViewerCamera, ViewerError, ViewerFace, ViewerRoom,
};
use crate::{FilePath, Session, SessionOptions};

const LAYERS: u32 = 60;
const MIDDLE: f64 = 110.0;
const HALF: f64 = 22.0;
const A_WHILE: Duration = Duration::from_secs(4);
const SIZE: u64 = 104_000_000;

static TOWER: LazyLock<Arc<DecodedFile>> = LazyLock::new(|| {
    Arc::new(DecodedFile::read_whole(
        tower().as_bytes(),
        ViewerRoom::Browser,
    ))
});

impl Viewer {
    pub fn examples() -> Vec<(&'static str, Self)> {
        let session = nobody();
        let whole = Self::showing_the_tower(&session);

        let changed = |change: fn(&mut Self)| {
            let mut viewer = whole.clone();

            change(&mut viewer);
            viewer
        };

        vec![
            ("A layer from above", changed(|viewer| viewer.go_to(20))),
            (
                "A layer that is being printed",
                changed(|viewer| {
                    let layer = viewer.file().map(|file| file.paths.layers()[20]);

                    viewer.place = layer.and_then(|layer| {
                        let half_way = u64::midpoint(layer.begins_at, layer.ends_at);

                        viewer.file()?.paths.place_at(half_way)
                    });
                    viewer.follow(true);
                }),
            ),
            (
                "In space, by speed",
                changed(|viewer| {
                    viewer.look_from(ViewerCamera::on(ViewerFace::InSpace));
                    viewer.colour_by(Colouring::Speed);
                }),
            ),
        ]
    }

    fn showing_the_tower(session: &Session) -> Self {
        let mut viewer = Self::within(ViewerRoom::Browser);

        viewer.load(session, &example_file(), Duration::ZERO);
        viewer.open(session, Arc::clone(&TOWER));
        viewer.is_an_example = true;
        viewer
    }
}

impl ViewerBlank {
    pub fn examples() -> Vec<Self> {
        let session = nobody();
        let path = example_file();

        let mut named = Viewer::within(ViewerRoom::Phone);
        let mut reading = Viewer::default();

        named.name(Some(path.clone()));
        reading.load(&session, &path, Duration::ZERO);

        let mut failed = reading.clone();

        reading.is_as_large_as(SIZE);
        reading.has_read(SIZE / 3);
        failed.fail(&ViewerError::Gone);

        [Viewer::default(), named, reading, failed]
            .iter()
            .filter_map(|viewer| Self::of(&session, viewer, A_WHILE))
            .collect()
    }
}

fn nobody() -> Session {
    Session::new(SessionOptions::new("example", "1", ClientKind::Other))
}

fn example_file() -> FilePath {
    FilePath::gcodes()
        .join("tower.gcode")
        .unwrap_or_else(FilePath::gcodes)
}

fn tower() -> String {
    let mut gcode = "G90\nM83\n".to_owned();

    for layer in 0..LAYERS {
        write_a_layer(&mut gcode, layer);
    }

    gcode
}

fn write_a_layer(gcode: &mut String, layer: u32) {
    let height = f64::from(layer + 1) * 0.5;
    let half = (f64::from(layer) / 9.0).sin().mul_add(4.0, HALF);

    let mut line = |words: std::fmt::Arguments<'_>| {
        let _a_string_takes_everything = writeln!(gcode, "{words}");
    };

    line(format_args!(";LAYER_CHANGE"));
    line(format_args!("G1 Z{height:.2} F900"));

    for (kind, inset, speed) in [("Inner wall", 0.5, 9000), ("Outer wall", 0.0, 4800)] {
        let side = half - inset;
        let [low, high] = [MIDDLE - side, MIDDLE + side];

        line(format_args!("G0 X{low:.2} Y{low:.2} F15000"));
        line(format_args!(";TYPE:{kind}"));
        line(format_args!("G1 X{high:.2} Y{low:.2} E1 F{speed}"));
        line(format_args!("G3 X{high:.2} Y{high:.2} I-9 J{side:.2} E1"));
        line(format_args!("G1 X{low:.2} Y{high:.2} E1"));
        line(format_args!("G1 X{low:.2} Y{low:.2} E1"));
    }

    let is_solid = layer < 2 || layer + 2 >= LAYERS;
    let (kind, lines) = if is_solid {
        ("Top surface", 40)
    } else {
        ("Sparse infill", 8)
    };
    let side = half - 1.0;

    line(format_args!(";TYPE:{kind}"));

    for index in 0..=lines {
        let along = 2.0f64.mul_add(side * f64::from(index) / f64::from(lines), MIDDLE - side);
        let [near, far] = if index % 2 == 0 {
            [MIDDLE - side, MIDDLE + side]
        } else {
            [MIDDLE + side, MIDDLE - side]
        };

        let [from, to] = if layer.is_multiple_of(2) {
            [[along, near], [along, far]]
        } else {
            [[near, along], [far, along]]
        };

        line(format_args!("G0 X{:.2} Y{:.2} F15000", from[0], from[1]));
        line(format_args!("G1 X{:.2} Y{:.2} E1 F12000", to[0], to[1]));
    }

    if layer < LAYERS / 3 {
        line(format_args!(";TYPE:Support"));

        for index in 0..10 {
            let x = f64::from(index).mul_add(3.0, MIDDLE + HALF + 8.0);

            line(format_args!("G0 X{x:.2} Y95 F15000"));
            line(format_args!("G1 X{x:.2} Y125 E1 F6000"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ShownViewer;

    #[test]
    fn every_state_of_the_viewer_has_an_example() {
        let session = nobody();
        let shown: Vec<_> = Viewer::examples()
            .iter()
            .filter_map(|(_, viewer)| ShownViewer::of(&session, viewer))
            .collect();
        let blanks: Vec<_> = ViewerBlank::examples()
            .into_iter()
            .map(|blank| blank.title)
            .collect();

        assert_eq!(shown.len(), 3);
        assert!(shown[1].follows && shown[1].printed.is_some());
        assert!(shown.iter().all(|shown| shown.legend.entries.len() >= 3));
        assert_eq!(
            blanks,
            [
                "No file is open",
                "tower.gcode",
                "Reading tower.gcode",
                "tower.gcode was not read"
            ]
        );
    }
}
