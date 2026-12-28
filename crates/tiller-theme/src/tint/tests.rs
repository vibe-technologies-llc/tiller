use super::*;

const ORANGE: Colour = Colour {
    red: 230,
    green: 120,
    blue: 20,
};

fn picture(channels: Channels, colours: &[([u8; 3], usize)]) -> Vec<u8> {
    colours
        .iter()
        .flat_map(|([red, green, blue], count)| {
            let pixel = match channels {
                Channels::Bgra => [*blue, *green, *red, 255],
                Channels::Rgba => [*red, *green, *blue, 255],
            };

            pixel.repeat(count * EVERY_NTH_PIXEL)
        })
        .collect()
}

#[test]
fn the_colour_most_of_a_picture_is_made_of_stands_for_it_in_either_order_of_channels() {
    for channels in [Channels::Bgra, Channels::Rgba] {
        let orange_on_grey = picture(
            channels,
            &[([60, 60, 60], 80), ([230, 120, 20], 20), ([20, 60, 200], 5)],
        );

        assert_eq!(main_colour(&orange_on_grey, channels), Some(ORANGE));
    }
}

#[test]
fn pixels_read_in_the_wrong_order_change_red_for_blue() {
    let orange = picture(Channels::Rgba, &[([230, 120, 20], 10)]);

    let swapped = main_colour(&orange, Channels::Bgra).unwrap();

    assert_eq!((swapped.red, swapped.blue), (ORANGE.blue, ORANGE.red));
}

#[test]
fn a_grey_see_through_or_empty_picture_has_no_colour_of_its_own() {
    let grey = picture(Channels::Rgba, &[([90, 92, 91], 50)]);

    assert_eq!(main_colour(&grey, Channels::Rgba), None);
    assert_eq!(main_colour(&[0; 400], Channels::Rgba), None);
    assert_eq!(main_colour(&[], Channels::Bgra), None);
}
