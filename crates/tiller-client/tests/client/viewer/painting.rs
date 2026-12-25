use std::{collections::HashSet, time::Duration};

use tiller_client::{
    Colouring, Easel, Hue, Nudge, Painting, PaintingDue, Viewer, ViewerCamera, ViewerFace,
    ViewerScene, ViewerStep,
};

use super::{AREA, Bench, INKS, NOW, at_rest, just_after, printing};

const OUTER_WALL: Hue = Hue(0x00e4_6703);

fn scene(viewer: &Viewer) -> ViewerScene {
    viewer.scene(INKS, AREA, 1.0).unwrap()
}

fn painted(viewer: &Viewer) -> Painting {
    Painting::of(scene(viewer), false, None).finish()
}

fn share_of(painting: &Painting, hue: Hue) -> usize {
    let [_, red, green, blue] = hue.0.to_be_bytes();

    painting
        .pixels()
        .chunks(4)
        .filter(|pixel| *pixel == [red, green, blue, u8::MAX])
        .count()
}

fn hues(painting: &Painting) -> HashSet<[u8; 4]> {
    painting
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .collect()
}

#[test]
fn a_layer_is_painted_in_the_colour_of_its_lines_over_the_one_below() {
    let bench = Bench::live(at_rest());

    let mut viewer = bench.opened();

    let top = painted(&viewer);

    assert_eq!(share_of(&top, OUTER_WALL), 0);
    assert!(share_of(&top, INKS.below) > 100);
    assert!(share_of(&top, Hue(0x00b1_6950)) > 50);

    viewer.descend(1);

    let bottom = painted(&viewer);

    assert!(share_of(&bottom, OUTER_WALL) > 100);
    assert_eq!(share_of(&bottom, INKS.below), 0);
}

#[test]
fn what_is_still_to_come_is_thinner_than_what_is_printed() {
    let half_way = just_after("G1 X110 Y110 E5");
    let bench = Bench::live(printing("two.gcode", half_way));

    let mut viewer = bench.opened();

    let followed = share_of(&painted(&viewer), OUTER_WALL);

    viewer.climb(1);

    let to_come = painted(&viewer);

    let nothing_on = Bench::live(at_rest());
    let mut whole = nothing_on.opened();

    whole.descend(1);

    let printed = share_of(&painted(&whole), OUTER_WALL);

    assert!(followed > printed / 3 && followed < printed);
    assert_eq!(share_of(&to_come, Hue(0x00b1_6950)), 0);
    assert!(hues(&to_come).len() > hues_of_an_empty_bed());
}

fn hues_of_an_empty_bed() -> usize {
    3
}

#[test]
fn moves_are_painted_only_when_asked_for() {
    let bench = Bench::live(at_rest());

    let mut viewer = bench.opened();

    let without = hues(&painted(&viewer));

    viewer.show_moves(true);

    let with = hues(&painted(&viewer));

    assert!(with.len() > without.len());
}

#[test]
fn it_is_painted_in_space_from_every_side_and_never_beyond_the_picture() {
    let bench = Bench::live(at_rest());

    let mut viewer = bench.opened();

    viewer.look_from(ViewerCamera::on(ViewerFace::InSpace));

    for nudge in Nudge::ALL.into_iter().cycle().take(12) {
        viewer.step(ViewerStep::Aside(nudge));

        for is_quick in [true, false] {
            let painting = Painting::of(scene(&viewer), is_quick, None).finish();

            assert_eq!(painting.size(), [800, 800]);
            assert_eq!(painting.pixels().len(), 800 * 800 * 4);
            assert!(hues(&painting).len() > hues_of_an_empty_bed());
        }
    }
}

#[test]
fn a_print_that_goes_on_is_painted_over_the_ground_it_already_has() {
    let bench = Bench::live(printing("two.gcode", just_after("G1 X110 Y10 E5 F1200")));

    let viewer = bench.opened();
    let first = painted(&viewer);

    let mut later = viewer.clone();
    let mut bench = bench;

    bench.report(&serde_json::json!({
        "virtual_sdcard": {"file_position": just_after("G1 X10 Y110 E5")}
    }));
    later.hear(&bench.session);

    let over = Painting::of(scene(&later), false, Some(first)).finish();
    let anew = painted(&later);

    assert_eq!(over.pixels(), anew.pixels());
}

#[test]
fn blue_first_is_the_same_picture_for_whoever_wants_it_so() {
    let bench = Bench::live(at_rest());

    let painting = painted(&bench.opened());
    let swapped = painting.pixels_blue_first();

    assert!(
        painting
            .pixels()
            .chunks(4)
            .zip(swapped.chunks(4))
            .all(|(one, other)| one == [other[2], other[1], other[0], other[3]])
    );
}

fn shown(easel: &mut Easel, now: Duration) -> Option<bool> {
    let (scene, is_quick) = match easel.due(now) {
        PaintingDue::Quick(scene) => (scene, true),
        PaintingDue::Whole(scene) => (scene, false),
        PaintingDue::Nothing | PaintingDue::At(_) => return None,
    };

    easel.shows(scene, is_quick);
    Some(is_quick)
}

#[test]
fn what_is_moved_by_hand_is_painted_quickly_and_whole_once_it_rests() {
    let bench = Bench::live(at_rest());

    let mut viewer = bench.opened();
    let mut easel = Easel::default();

    easel.put_up(Some(scene(&viewer)), NOW);

    assert_eq!(shown(&mut easel, NOW), Some(true));

    viewer.descend(1);
    easel.put_up(Some(scene(&viewer)), NOW + Duration::from_millis(100));

    assert_eq!(
        shown(&mut easel, NOW + Duration::from_millis(100)),
        Some(true)
    );

    let PaintingDue::At(rested) = easel.due(NOW + Duration::from_millis(101)) else {
        panic!("it paints the whole before the hand rests");
    };

    assert_eq!(shown(&mut easel, rested), Some(false));
    assert_eq!(easel.due(rested), PaintingDue::Nothing);
}

#[test]
fn a_print_that_goes_on_is_painted_whole_at_once_and_the_same_scene_never_twice() {
    let mut bench = Bench::live(printing("two.gcode", just_after("G1 X110 Y10 E5 F1200")));

    let mut viewer = bench.opened();
    let mut easel = Easel::default();

    easel.put_up(Some(scene(&viewer)), NOW);
    shown(&mut easel, NOW);
    shown(&mut easel, NOW + Duration::from_secs(1));

    assert!(!easel.put_up(Some(scene(&viewer)), NOW + Duration::from_secs(1)));

    bench.report(&serde_json::json!({
        "virtual_sdcard": {"file_position": just_after("G1 X10 Y110 E5")}
    }));
    viewer.hear(&bench.session);

    assert!(easel.put_up(Some(scene(&viewer)), NOW + Duration::from_secs(1)));
    assert_eq!(shown(&mut easel, NOW + Duration::from_secs(1)), Some(false));
}

#[test]
fn a_painting_nobody_waits_for_any_more_is_dropped_and_a_quick_one_is_finished() {
    let bench = Bench::live(at_rest());

    let mut viewer = bench.opened();
    let mut easel = Easel::default();
    let first = scene(&viewer);

    easel.put_up(Some(first.clone()), NOW);

    assert!(!easel.is_to_be_dropped(&first, false));

    viewer.colour_by(Colouring::Speed);
    viewer.descend(1);
    easel.put_up(Some(scene(&viewer)), NOW);

    assert!(easel.is_to_be_dropped(&first, false));
    assert!(!easel.is_to_be_dropped(&first, true));

    easel.put_up(None, NOW);

    assert!(easel.is_empty() && easel.is_to_be_dropped(&first, true));
}
