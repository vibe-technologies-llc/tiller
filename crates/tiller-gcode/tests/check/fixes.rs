use tiller_gcode::language::apply;

use crate::shared::{all_told, assert_nothing_found, check};

fn fixed(gcode: &str) -> String {
    let report = check(gcode);

    let [found] = report.findings.as_slice() else {
        panic!("{:?}", all_told(&report));
    };

    let place = found.first.as_ref().unwrap();
    let fix = found.fix.clone().unwrap();

    let starts_at = usize::try_from(place.starts_at).unwrap();
    let line = gcode[starts_at..].lines().next().unwrap();

    let mended = String::from_utf8(apply(line.as_bytes(), &[fix.edit])).unwrap();

    [
        &gcode[..starts_at],
        &mended,
        &gcode[starts_at + line.len()..],
    ]
    .concat()
}

#[test]
fn a_fix_leaves_nothing_to_find() {
    let cases = [
        ("G28\nG01 X10\n", "G28\nG1 X10\n"),
        ("G28\nG1 X10,5 Y3\n", "G28\nG1 X10.5 Y3\n"),
        ("G28\n# hello\n", "G28\n; hello\n"),
        ("G28\nM84", "G28\nM84\n"),
        (
            "SET_PRESURE_ADVANCE ADVANCE=0.05\n",
            "SET_PRESSURE_ADVANCE ADVANCE=0.05\n",
        ),
        (
            "SET_PRESSURE_ADVANCE ADVANC=0.05\n",
            "SET_PRESSURE_ADVANCE ADVANCE=0.05\n",
        ),
    ];

    for (broken, expected) in cases {
        let mended = fixed(broken);

        assert_eq!(mended, expected);

        assert_nothing_found(&check(&mended));
    }
}
