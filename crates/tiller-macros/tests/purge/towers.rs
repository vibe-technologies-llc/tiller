use crate::{
    bed_mesh::MeshSection,
    brims::{assert_clear_of, beds, labelled, printing, ring, summary_of},
    klipper::Motion,
    printer::{Call, Printer, Rect},
    render::{render, render_mesh},
};

fn without_labels(gcode: &str) -> String {
    gcode
        .split_inclusive('\n')
        .filter(|line| !line.starts_with("EXCLUDE_OBJECT"))
        .collect()
}

fn tower_in_front_of(part: Rect) -> Rect {
    let [left, front] = part.minimum;

    Rect::new([left + 5.0, front - 35.0], [left + 35.0, front - 10.0])
}

fn printed_both_ways(printer: &Printer, part: Rect, beside_it: &str) -> [(Printer, Call); 2] {
    let gcode = labelled(part, beside_it);

    [gcode.clone(), without_labels(&gcode)]
        .map(|gcode| printing(printer.clone(), &summary_of(&gcode)))
}

#[test]
fn a_purge_and_a_park_are_clear_of_a_prime_tower_and_the_part() {
    for (printer, part) in beds() {
        let tower = tower_in_front_of(part);
        let printer_with_labels = printer.clone().with_parts(&[part]);

        let by_labels_alone = render(&printer_with_labels, &Call::default());
        let in_the_way = Motion::run(&printer, &by_labels_alone.gcode).unwrap();

        assert!(in_the_way.deposit_area().gap_to(&tower) < 0.0);

        for (printer, call) in printed_both_ways(&printer, part, &ring("Prime tower", tower)) {
            assert_clear_of(&printer, &call, tower);
            assert_clear_of(&printer, &call, part);
        }
    }
}

#[test]
fn a_mesh_covers_the_parts_and_their_brim_and_not_the_prime_tower() {
    let meshes = [
        MeshSection::rectangular([10.0; 2], [225.0; 2], [9, 9]),
        MeshSection::round(110.0, 9),
    ];
    let around_the_part = [
        "from 82.0,82.0 to 138.0,138.0",
        "from -28.0,-28.0 to 28.0,28.0",
    ];

    for (((mut printer, part), mesh), words) in beds().into_iter().zip(meshes).zip(around_the_part)
    {
        printer.mesh = Some(mesh);

        let brim = ring("Brim", part.grown([8.0; 4]));
        let tower = ring("Prime tower", tower_in_front_of(part));

        let beside_a_tower = printed_both_ways(&printer, part, &(brim.clone() + &tower));
        let without_one = printed_both_ways(&printer, part, &brim);

        for ((printer, call), (_, alone)) in beside_a_tower.into_iter().zip(without_one) {
            let rendered = render_mesh(&printer, &call);

            assert!(rendered.says(words), "{rendered:?}");
            assert_eq!(rendered, render_mesh(&printer, &alone));
        }
    }
}

#[test]
fn labels_beside_a_prime_tower_are_still_left_to_klippers_own_adaptation() {
    let [(mut printer, part), _] = beds();

    printer.mesh = Some(MeshSection::rectangular([10.0; 2], [225.0; 2], [9, 9]));

    let tower = ring("Prime tower", tower_in_front_of(part));
    let [(printer, call), _] = printed_both_ways(&printer, part, &tower);

    assert_eq!(
        render_mesh(&printer, &call).gcode,
        ["BED_MESH_CALIBRATE ADAPTIVE=1 ADAPTIVE_MARGIN=0.000"]
    );
}
