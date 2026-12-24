use tiller_gcode::check::Finding;

pub fn assert_places_are_in_the_text(gcode: &[u8], findings: &[Finding]) {
    let lines = gcode.split(|byte| *byte == b'\n').collect::<Vec<_>>();

    for place in findings.iter().filter_map(|finding| finding.first.as_ref()) {
        let starts_at = usize::try_from(place.starts_at).unwrap();
        let number = usize::try_from(place.line).unwrap();
        let line = lines[number - 1];

        assert!(gcode[starts_at..].starts_with(line));
        assert!(line.get(place.range.clone()).is_some());

        if let Ok(line) = str::from_utf8(line) {
            assert!(line.get(place.range.clone()).is_some());
        }
    }

    for finding in findings {
        let _ = (finding.severity(), finding.problem.title());
    }
}
