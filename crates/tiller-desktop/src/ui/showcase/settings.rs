use gpui::{App, Context, Window, div, prelude::*, px};
use tiller_client::{
    Look, OfferedPreset, PresetRow, QrCode, ReceiverRow, ShownThemes, ThemeChoice,
};
use tiller_theme::BUILT_IN;

use super::REFUSED;
use crate::ui::{
    pages::{offered_line, preset_line, receiver_line, theme_line, theme_sample},
    parts::{button::Button, card::Card, qr::QrPicture, switch::Switch},
    skin::Skin,
};

pub fn settings<V: 'static>(
    look: &Look,
    on_look: fn(&mut V, Look),
    window: &mut Window,
    cx: &mut Context<V>,
) -> [Card; 4] {
    let skin = Skin::of(cx);
    let showcase = cx.entity();

    let mut lines: Vec<_> = ShownThemes::of(None, look, false)
        .rows
        .iter()
        .map(|row| {
            let (showcase, row, look) = (showcase.clone(), row.clone(), look.clone());
            let shown = row.clone();

            let on_pick = move |_: &mut Window, cx: &mut App| {
                let mut look = look.clone();

                look.choose(ThemeChoice::One, false);
                look.pick(&row.id, &row.theme);
                showcase.update(cx, |showcase, cx| {
                    on_look(showcase, look);
                    cx.notify();
                });
            };

            div()
                .flex()
                .child(theme_line(&shown, None, on_pick, window, cx))
        })
        .collect();

    let refused = ShownThemes::of(None, &Look::default(), false).rows.pop();

    lines.extend(refused.map(|mut row| {
        row.id.push_str(" refused");
        row.faint = Some("Some of it is hard to read");

        div().flex().child(theme_line(
            &row,
            Some(REFUSED.into()),
            |_, _| {},
            window,
            cx,
        ))
    }));

    let presets: Vec<_> = PresetRow::examples()
        .iter()
        .zip([None, Some(REFUSED.into())])
        .map(|(row, refused)| preset_line(row, refused, |_, _| {}, |_, _| {}, skin))
        .collect();
    let taker = Button::new("take-over", OfferedPreset::TAKE).on_press(|_, _| {});

    [
        Card::new("Themes to pick").child(div().flex().flex_col().gap(px(4.0)).children(lines)),
        Card::new("A theme tried on").children(BUILT_IN.map(|theme| theme_sample(&theme.theme()))),
        Card::new("Temperature presets")
            .children(presets)
            .child(offered_line(&OfferedPreset::example(), taker, skin)),
        notices(skin),
    ]
}

fn notices(skin: Skin) -> Card {
    let row = ReceiverRow::example();
    let switch = Switch::new(
        "told",
        format!("Tell {}", row.name),
        row.is_on,
        |_, _, _| {},
    );
    let code = QrCode::example().map(|code| {
        div()
            .flex()
            .child(QrPicture::new(code, "An example of a QR code"))
    });

    Card::new("Notices")
        .child(receiver_line(
            &row,
            switch,
            |_, _| {},
            |_, _| {},
            |_, _| {},
            skin,
        ))
        .children(code)
}
