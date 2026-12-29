mod beds;
mod cameras;
mod checks;
mod dashboard;
mod editors;
mod files;
mod found;
#[cfg(all(test, target_os = "linux"))]
mod lab;
mod lights;
mod machine;
mod queue;
mod sensors;
mod settings;
mod setup;
mod spools;
mod switcher;
mod timelapse;
mod updates;
mod viewers;

use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, IntoElement, Render, Window, div, prelude::*, px,
};
use tiller_client::{
    Action, BarSeries, Column, ConsoleEntry, ConsoleFilter, ConsoleFilters, Figure, Notice,
    PrintRow, Ranked, Scale, ShownChange, ShownLine, Tone, Unit, Vocabulary, format,
};

use crate::ui::{
    controls::{ActionButton, Controls, question_body},
    fonts::MONO,
    overlays::Overlays,
    pages::{Knobs, print_line},
    parts::{
        bar_chart::BarChart,
        button::{Button, Look},
        card::Card,
        changed_lines::ChangedLines,
        choice::Choice,
        command_line::{CommandField, Draft},
        empty::Empty,
        figures::Figures,
        glow::Glow,
        icon::{Glyph, Icon},
        labelled::Labelled,
        list::{Chosen, List},
        log::{Log, Reused},
        menu::{Menu, MenuItem, Trigger},
        number_field::{NumberField, Settled},
        picture::Picture,
        progress::Progress,
        ranking::Ranking,
        slider::Slider,
        switch::Switch,
        tabs::Tabs,
        target_field::TargetField,
        text_field::TextField,
        toggle::{Toggle, explanation},
    },
    skin::Skin,
};

const NOZZLE: Scale = Scale {
    lowest: 0.0,
    highest: 300.0,
    step: 5.0,
    decimals: 0,
};
const OFFSET: Scale = Scale {
    lowest: -2.0,
    highest: 2.0,
    step: 0.05,
    decimals: 3,
};
const PERCENT: Scale = Scale {
    lowest: 0.0,
    highest: 100.0,
    step: 1.0,
    decimals: 0,
};
const REFUSED: &str = "Not during a print";
const LONG_LIST: usize = 5000;
const TWO_COLUMNS_FROM: f32 = 1100.0;

pub struct Showcase {
    overlays: Entity<Overlays>,
    now: fn() -> Duration,
    actions: Vec<Entity<ActionButton>>,
    texts: [Entity<TextField>; 3],
    masked: Entity<TextField>,
    beds: Vec<beds::Bed>,
    viewers: Vec<viewers::OpenExample>,
    editors: Vec<editors::EditedExample>,
    numbers: Vec<Entity<NumberField>>,
    targets: Vec<Entity<TargetField>>,
    sliders: [Entity<Slider>; 2],
    menu: Entity<Menu>,
    list: Entity<List>,
    charts: [Entity<BarChart>; 3],
    changed_lines: Entity<ChangedLines>,
    files: Entity<files::ShownFiles>,
    knobs: Entity<Knobs>,
    lights: lights::StripsOfLights,
    log: Entity<Log>,
    command: Entity<CommandField>,
    lines: Vec<ConsoleEntry>,
    filters: ConsoleFilters,
    look: tiller_client::Look,
    is_sensing: bool,
    is_lit: bool,
    is_open: bool,
    tab: usize,
    step: usize,
    said: String,
}

struct Example {
    overlays: Entity<Overlays>,
    no: FocusHandle,
}

impl Showcase {
    fn menu(window: &mut Window, cx: &mut Context<Self>) -> Entity<Menu> {
        let menu = cx.new(|cx| {
            Menu::new(
                "File",
                Trigger::Button,
                |_, _| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child("Menu")
                        .child(Glyph::new(Icon::Down))
                        .into_any_element()
                },
                window,
                cx,
            )
        });
        let showcase = cx.weak_entity();

        menu.update(cx, |menu, cx| {
            let item = |label: &'static str| {
                let showcase = showcase.clone();

                MenuItem::new(label, move |_, cx| {
                    let _the_page_may_be_gone = showcase.update(cx, |showcase, cx| {
                        showcase.said = format!("Chosen: {label}");
                        cx.notify();
                    });
                })
            };

            menu.offer(
                vec![
                    item("Rename").icon(Icon::Pencil),
                    item("Move").current(true),
                    item("Print")
                        .icon(Icon::Printer)
                        .refused(Some("Not during a print")),
                    item("Delete").icon(Icon::Bin).starting_a_group(),
                ],
                cx,
            );
        });

        menu
    }

    pub fn new(
        controls: Option<Controls>,
        overlays: Entity<Overlays>,
        now: fn() -> Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let list = cx.new(|cx| List::new("Files", LONG_LIST, file_row, cx));

        cx.subscribe(&list, |showcase, _, Chosen(index), cx| {
            showcase.said = format!("Chosen: row {}", index + 1);
            cx.notify();
        })
        .detach();

        let log = cx.new(|cx| Log::new("Console", cx));

        cx.subscribe_in(&log, window, |showcase, _, Reused(text), window, cx| {
            showcase
                .command
                .update(cx, |command, cx| command.reuse(text, window, cx));
        })
        .detach();

        let mut showcase = Self {
            overlays,
            now,
            actions: Self::actions(controls, cx),
            texts: Self::texts(window, cx),
            masked: Self::masked(window, cx),
            beds: beds::beds(cx),
            viewers: viewers::viewers(cx),
            editors: editors::editors(window, cx),
            numbers: Self::numbers(window, cx),
            targets: Self::targets(window, cx),
            sliders: Self::sliders(cx),
            menu: Self::menu(window, cx),
            list,
            charts: Self::charts(cx),
            files: cx.new(|_| files::ShownFiles::default()),
            knobs: cameras::knobs(window, cx),
            lights: lights::StripsOfLights::new(window, cx),
            changed_lines: cx.new(|cx| {
                let label = ShownChange::label_of("printer.cfg");

                ChangedLines::new(label, ShownLine::examples(), cx)
            }),
            log,
            command: Self::command(window, cx),
            lines: Vec::new(),
            filters: ConsoleFilters::default(),
            look: tiller_client::Look::default(),
            is_sensing: true,
            is_lit: false,
            is_open: false,
            tab: 0,
            step: 1,
            said: "Nothing chosen yet".to_owned(),
        };

        for said in ConsoleEntry::EXAMPLES {
            showcase.say(said, cx);
        }

        showcase
    }

    fn actions(controls: Option<Controls>, cx: &mut Context<Self>) -> Vec<Entity<ActionButton>> {
        controls
            .into_iter()
            .flat_map(|controls| {
                [
                    (Action::Pause, Look::Plain),
                    (Action::Resume, Look::Plain),
                    (Action::Cancel, Look::Danger),
                ]
                .map(|(action, look)| (controls.clone(), action, look))
            })
            .map(|(controls, action, look)| {
                cx.new(|cx| ActionButton::new(controls, action, look, cx))
            })
            .collect()
    }

    fn command(window: &mut Window, cx: &mut Context<Self>) -> Entity<CommandField> {
        let showcase = cx.weak_entity();
        let send = move |script: &str, cx: &mut App| {
            let said = format!("{}{script}", ConsoleEntry::EXAMPLE_OF_A_COMMAND);

            showcase
                .update(cx, |showcase, cx| showcase.say(&said, cx))
                .is_ok()
        };

        cx.new(|cx| {
            CommandField::new(
                Draft::default(),
                |_| Vocabulary::example(),
                send,
                window,
                cx,
            )
        })
    }

    fn say(&mut self, said: &str, cx: &mut Context<Self>) {
        let serial = self.lines.last().map_or(0, |line| line.serial + 1);

        self.lines
            .push(ConsoleEntry::example(serial, (self.now)(), said));
        self.show_the_lines(cx);
    }

    fn show_the_lines(&self, cx: &mut Context<Self>) {
        let filters = self.filters;

        self.log.update(cx, |log, cx| {
            log.show(self.lines.iter().filter(|line| filters.show(line)), cx);
        });
    }

    fn console(&self, cx: &Context<Self>) -> Card {
        let showcase = cx.entity();
        let toggles = ConsoleFilter::ALL.map(|filter| {
            let showcase = showcase.clone();

            Toggle::new(
                filter.label(),
                filter.label(),
                self.filters.is_on(filter),
                move |is_on, _, cx| {
                    showcase.update(cx, |showcase, cx| {
                        showcase.filters.turn(filter, is_on);
                        showcase.show_the_lines(cx);
                        cx.notify();
                    });
                },
            )
            .about(filter.about())
        });
        let skin = Skin::of(cx);
        let explanations = ConsoleFilter::ALL
            .into_iter()
            .filter_map(ConsoleFilter::about)
            .map(|words| explanation(words, skin));

        Card::new("Console")
            .child(cluster().children(toggles))
            .children(explanations)
            .child(div().h(px(240.0)).child(self.log.clone()))
            .child(self.command.clone())
    }

    fn texts(window: &mut Window, cx: &mut Context<Self>) -> [Entity<TextField>; 3] {
        ["", "Voron 2.4 in the workshop", "a b"].map(|text| {
            cx.new(|cx| {
                let mut field = TextField::new("Printer", "voron.local", window, cx);

                field.set_text(text.to_owned(), cx);
                field
            })
        })
    }

    fn masked(window: &mut Window, cx: &mut Context<Self>) -> Entity<TextField> {
        cx.new(|cx| {
            let mut field = TextField::new("Password", "", window, cx).masked();

            field.set_text("not a password".to_owned(), cx);
            field
        })
    }

    fn numbers(window: &mut Window, cx: &mut Context<Self>) -> Vec<Entity<NumberField>> {
        [
            ("Nozzle", 215.0, NOZZLE, "°C", None),
            ("Z offset", -0.05, OFFSET, "mm", None),
            ("Bed", 60.0, NOZZLE, "°C", Some(REFUSED)),
        ]
        .into_iter()
        .map(|(label, value, scale, unit, refused)| {
            let field = cx.new(|cx| {
                let mut field = NumberField::new(label, value, scale, unit, window, cx);

                field.refuse(refused.map(Into::into), cx);
                field
            });

            cx.subscribe(&field, move |showcase, _, Settled(value), cx| {
                showcase.said = format!("{label}: {} {unit}", scale.show(*value));
                cx.notify();
            })
            .detach();
            field
        })
        .collect()
    }

    fn targets(window: &mut Window, cx: &mut Context<Self>) -> Vec<Entity<TargetField>> {
        [
            ("Hotend", 215.0, None),
            ("Heater bed", 0.0, None),
            ("Chamber", 45.0, Some(REFUSED)),
        ]
        .into_iter()
        .map(|(name, target, refused)| {
            let showcase = cx.weak_entity();
            let enter = move |celsius: f64, cx: &mut App| {
                let _the_page_may_be_gone = showcase.update(cx, |showcase, cx| {
                    showcase.said = format!("{name}: {} °C", NOZZLE.show(celsius));
                    cx.notify();
                });
                None
            };

            cx.new(|cx| {
                let mut field = TargetField::new(name, target, NOZZLE, enter, window, cx);

                field.refuse(refused.map(Into::into), cx);
                field
            })
        })
        .collect()
    }

    fn sliders(cx: &mut Context<Self>) -> [Entity<Slider>; 2] {
        let showcase = cx.weak_entity();
        let released = move |value, _: &mut Window, cx: &mut App| {
            let _the_page_may_be_gone = showcase.update(cx, |showcase, cx| {
                showcase.sliders[0].update(cx, |slider, cx| slider.report(value, cx));
            });
            None
        };

        [
            cx.new(|cx| {
                let mut slider = Slider::new("Part fan", 40.0, PERCENT, "%", released, cx);

                slider.note(Some("1240 rpm".into()), cx);
                slider
            }),
            cx.new(|cx| {
                Slider::new("Chamber fan", 70.0, PERCENT, "%", |_, _, _| None, cx)
                    .refused("Klipper controls this by itself")
            }),
        ]
    }

    fn charts(cx: &mut Context<Self>) -> [Entity<BarChart>; 3] {
        let metres = a_fortnight_of_metres();
        let hours = BarSeries {
            unit: Unit::Hours,
            ..metres.clone()
        };
        let nothing = BarSeries {
            columns: Vec::new(),
            ..metres.clone()
        };

        [
            ("Filament", 0, metres),
            ("Hours", 1, hours),
            ("Nothing", 0, nothing),
        ]
        .map(|(label, line, series)| cx.new(|cx| BarChart::new(label, line, series, cx)))
    }

    fn statistics(&self) -> Card {
        let figures = [
            ("Prints", "42", ""),
            ("Weight", "1.84 kg", "Of 40 of 42 prints"),
            (
                "Longest print",
                "19 h 40 min",
                "a_rather_long_name_for_a_bracket.gcode",
            ),
        ]
        .map(|(label, value, note)| Figure {
            label,
            value: value.to_owned(),
            note: note.to_owned(),
        })
        .to_vec();
        let ranked = [
            ("Finished", "36", 0.86, Some(Tone::Good)),
            ("Cancelled", "4", 0.1, Some(Tone::Quiet)),
            ("Cut off", "1", 0.02, Some(Tone::Warning)),
            ("Failed", "1", 0.02, Some(Tone::Danger)),
            ("PLA", "120.40 m", 0.7, None),
        ]
        .map(|(name, value, share, tone)| Ranked {
            name: name.to_owned(),
            value: value.to_owned(),
            note: "What there is to say of it".to_owned(),
            share,
            tone,
        })
        .to_vec();

        Card::new("Figures, bars and ranks")
            .child(Figures::new(figures, 3))
            .children(self.charts.iter().cloned())
            .child(Ranking::new("Outcomes", ranked))
    }

    fn buttons(&self, cx: &Context<Self>) -> Card {
        let showcase = cx.entity();

        Card::new("Buttons")
            .tool(Button::icon_only("refresh", "Refresh", Icon::Restart).on_press(|_, _| {}))
            .child(
                cluster()
                    .child(Button::new("plain", "Plain").on_press(|_, _| {}))
                    .child(
                        Button::new("primary", "Primary")
                            .look(Look::Primary)
                            .on_press(|_, _| {}),
                    )
                    .child(
                        Button::new("danger", "Danger")
                            .look(Look::Danger)
                            .on_press(|_, _| {}),
                    )
                    .child(
                        Button::new("bare", "Bare")
                            .look(Look::Bare)
                            .on_press(|_, _| {}),
                    )
                    .child(
                        Button::new("with-icon", "With an icon")
                            .icon(Icon::Restart)
                            .on_press(|_, _| {}),
                    )
                    .child(
                        Button::new("with-colour", "With a colour")
                            .glowing([255, 102, 0])
                            .on_press(|_, _| {}),
                    )
                    .child(
                        Button::new("with-more", "With more below")
                            .expanded(self.is_open)
                            .on_press(move |_, cx| {
                                showcase.update(cx, |showcase, cx| {
                                    showcase.is_open = !showcase.is_open;
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(
                cluster()
                    .child(Button::new("plain-off", "Plain").refused(Some(REFUSED)))
                    .child(
                        Button::new("primary-off", "Primary")
                            .look(Look::Primary)
                            .refused(Some(REFUSED)),
                    )
                    .child(
                        Button::new("danger-off", "Danger")
                            .look(Look::Danger)
                            .refused(Some(REFUSED)),
                    )
                    .child(Button::new("busy", "Busy").busy(true).on_press(|_, _| {}))
                    .child(
                        Button::icon_only("close-off", "Close", Icon::Close).refused(Some(REFUSED)),
                    ),
            )
            .child(cluster().children(self.actions.iter().cloned()))
    }

    fn fields(&self) -> [Card; 2] {
        let [empty, filled, wrong] = &self.texts;

        [
            Card::new("Text")
                .child(Labelled::new("Empty", empty).help("A name or an IP address."))
                .child(Labelled::new("Filled", filled))
                .child(
                    Labelled::new("With a problem", wrong)
                        .problem(Some("This is not an address of a printer.")),
                )
                .child(Labelled::new("Masked", &self.masked)),
            Card::new("Numbers")
                .children(self.numbers.iter().cloned())
                .children(
                    self.targets
                        .iter()
                        .map(|target| div().w(px(148.0)).child(target.clone())),
                )
                .children(self.sliders.iter().cloned()),
        ]
    }

    fn choices(&self, skin: Skin, cx: &mut Context<Self>) -> Card {
        let turned = |turn: fn(&mut Self, bool)| {
            let showcase = cx.entity();

            move |is_on: bool, _: &mut Window, cx: &mut App| {
                showcase.update(cx, |showcase, cx| {
                    turn(showcase, is_on);
                    cx.notify();
                });
            }
        };
        let selecting = cx.entity();
        let choosing = cx.entity();
        let spanning = cx.entity();
        let segmented = div().flex().child(
            Choice::new(
                "segments",
                "Time",
                ["7 days", "30 days", "A year"],
                self.tab,
                move |index, _, cx| {
                    spanning.update(cx, |showcase, cx| {
                        showcase.tab = index;
                        cx.notify();
                    });
                },
            )
            .segmented(),
        );

        Card::new("Choices")
            .child(Choice::new(
                "step",
                "Step, mm",
                ["0.1", "1", "10", "50"],
                self.step,
                move |step, _, cx| {
                    choosing.update(cx, |showcase, cx| {
                        showcase.step = step;
                        cx.notify();
                    });
                },
            ))
            .child(Switch::new(
                "sensor",
                "Filament sensor",
                self.is_sensing,
                turned(|showcase, is_on| showcase.is_sensing = is_on),
            ))
            .child(Switch::new(
                "light",
                "Light",
                self.is_lit,
                turned(|showcase, is_on| showcase.is_lit = is_on),
            ))
            .child(Switch::new("power", "Power", true, |_, _, _| {}).refused(Some(REFUSED)))
            .child(
                cluster()
                    .child(Glow::new(Some([255, 153, 64])))
                    .child("A light that is on")
                    .child(Glow::new(None))
                    .child("and one that is off"),
            )
            .child(Tabs::new(
                "tabs",
                "Files",
                ["G-code", "Configuration", "Logs"],
                self.tab,
                move |index, _, cx| {
                    selecting.update(cx, |showcase, cx| {
                        showcase.tab = index;
                        cx.notify();
                    });
                },
            ))
            .child(format!("Panel {}", self.tab + 1))
            .child(segmented)
            .child(
                cluster()
                    .child(self.menu.clone())
                    .child(div().text_color(skin.muted).child(self.said.clone())),
            )
    }

    fn overlays(&self) -> Card {
        let toasting = self.overlays.clone();
        let telling = self.overlays.clone();
        let asking = self.overlays.clone();

        Card::new("Dialog and toast").child(
            cluster()
                .child(
                    Button::new("open-dialog", "Open a dialog").on_press(move |window, cx| {
                        let example = cx.new(|cx| Example {
                            overlays: asking.clone(),
                            no: cx.focus_handle().tab_stop(true),
                        });
                        let first = example.read(cx).no.clone();

                        asking.update(cx, |overlays, cx| {
                            overlays.open("Delete benchy.gcode?", example, &first, window, cx);
                        });
                    }),
                )
                .child(
                    Button::new("refuse", "Refuse something").on_press(move |_, cx| {
                        toasting.update(cx, |overlays, cx| {
                            overlays.tell(
                                Notice {
                                    title: "Move X was refused".to_owned(),
                                    words: "Must home axis first: 260.000 10.000 5.000 [0.000]"
                                        .to_owned(),
                                },
                                cx,
                            );
                        });
                    }),
                )
                .child(
                    Button::new("news", "Tell some news").on_press(move |_, cx| {
                        telling.update(cx, |overlays, cx| {
                            overlays.tell_quietly(
                                Notice {
                                    title: "The time-lapse of benchy.gcode is ready".to_owned(),
                                    words: "It is among the videos on the page Time-lapse."
                                        .to_owned(),
                                },
                                cx,
                            );
                        });
                    }),
                ),
        )
    }

    fn cards(&mut self, window: &mut Window, cx: &mut Context<Self>) -> [Vec<Card>; 2] {
        let skin = Skin::of(cx);
        let [texts, numbers] = self.fields();
        let choices = self.choices(skin, cx);
        let look = self.look.clone();
        let of_the_settings = settings::settings(
            &look,
            |showcase: &mut Self, look| showcase.look = look,
            window,
            cx,
        );

        let mut left = vec![self.buttons(cx), texts, numbers, self.overlays()];

        left.extend(beds::by_hand_cards(skin));
        left.extend(self.beds.iter().map(beds::Bed::card));
        left.extend(viewers::shown(&self.viewers, skin));
        left.extend(editors::shown(&self.editors, skin));

        let mut right = vec![
            choices,
            Card::new("List, five thousand rows")
                .child(div().h(px(240.0)).child(self.list.clone())),
            self.statistics(),
            prints(skin),
            files::ShownFiles::card(&self.files),
            found::found(),
            found::strangers(skin),
            checks::checks(skin),
            queue::queue(skin),
            dashboard::arranged_cards(skin),
            dashboard::parts_of_a_plate(skin),
            spools::spools(skin),
            sensors::sensors(skin),
            setup::setup(self.changed_lines.clone()),
            machine::machine(skin),
            updates::updates(skin),
            timelapse::timelapse(skin),
        ];

        right.extend(cameras::cameras(&self.knobs, skin));
        right.push(self.lights.card());
        right.extend(of_the_settings);
        right.extend(switcher::switchers(skin));
        right.extend([
            self.console(cx),
            progresses(),
            icons(skin),
            Card::new("Empty state").child(
                Empty::new(
                    Icon::Files,
                    "No files yet",
                    "Send one from the slicer, or drop it here.",
                )
                .child(
                    Button::new("upload", "Upload")
                        .look(Look::Primary)
                        .on_press(|_, _| {}),
                ),
            ),
        ]);

        [left, right]
    }
}

impl Render for Showcase {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let [left, right] = self.cards(window, cx).map(|cards| column().children(cards));
        let is_wide = window.viewport_size().width >= px(TWO_COLUMNS_FROM);

        div()
            .flex()
            .when(!is_wide, Styled::flex_col)
            .items_start()
            .gap(px(20.0))
            .child(left.when(!is_wide, |column| column.w_full().flex_none()))
            .child(right.when(!is_wide, |column| column.w_full().flex_none()))
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let close = |overlays: Entity<Overlays>| {
            move |window: &mut Window, cx: &mut App| {
                overlays.update(cx, |overlays, cx| overlays.close(window, cx));
            }
        };

        question_body(
            "The file is gone for good.",
            Button::new("no", "Keep it")
                .focus(&self.no)
                .on_press(close(self.overlays.clone())),
            Button::new("yes", "Delete")
                .look(Look::Danger)
                .on_press(close(self.overlays.clone())),
            Skin::of(cx),
        )
    }
}

fn a_fortnight_of_metres() -> BarSeries {
    let columns = (18..=31)
        .map(|day| {
            let metres = f64::from((day * 7) % 11 * (day % 4));

            Column {
                name: day.to_string(),
                when: format!("{day} Dec"),
                value: metres,
                shown: format!("{metres:.2} m"),
                note: "2 prints".to_owned(),
            }
        })
        .collect();

    BarSeries {
        unit: Unit::Metres,
        grain: "day",
        columns,
    }
}

fn prints(skin: Skin) -> Card {
    let rows = [
        ("Printing now", Tone::Good, "benchy.gcode"),
        (
            "Klipper went away",
            Tone::Danger,
            "a_rather_long_name_for_a_bracket_v12.gcode",
        ),
    ]
    .map(|(outcome, tone, name)| PrintRow {
        id: "000001".to_owned(),
        name: name.to_owned(),
        folder: "brackets".to_owned(),
        outcome,
        tone,
        when: "Yesterday 23:40".to_owned(),
        how_long: "12 h 40 min".to_owned(),
        length: "120.40 m".to_owned(),
        weight: "≈ 359.1 g".to_owned(),
        picture: None,
        is_under_way: false,
        in_words: name.to_owned(),
    });

    Card::new("A print of the past").children(rows.map(|row| {
        div()
            .h(px(80.0))
            .child(print_line(&row, Picture::nothing_yet(skin), true, skin))
    }))
}

fn column() -> gpui::Div {
    div().flex().flex_col().flex_1().min_w_0().gap(px(20.0))
}

fn cluster() -> gpui::Div {
    div().flex().flex_wrap().items_center().gap(px(8.0))
}

fn progresses() -> Card {
    let bars = [
        (Tone::Quiet, 0.0),
        (Tone::Good, 0.42),
        (Tone::Warning, 0.42),
        (Tone::Danger, 0.8),
        (Tone::Good, 1.0),
    ];

    Card::new("Progress").children(
        bars.into_iter()
            .enumerate()
            .map(|(index, (tone, fraction))| {
                div()
                    .id(index)
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(Progress::new("Print", fraction, tone))
                    .child(
                        div()
                            .flex_none()
                            .w(px(64.0))
                            .text_right()
                            .font_family(MONO)
                            .child(format::progress(fraction)),
                    )
            }),
    )
}

fn icons(skin: Skin) -> Card {
    Card::new("Icons").child(
        div()
            .flex()
            .flex_wrap()
            .gap(px(12.0))
            .children(Icon::ALL.iter().map(|&icon| {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.0))
                    .w(px(76.0))
                    .text_size(px(12.0))
                    .child(Glyph::new(icon).size(px(24.0)))
                    .child(div().text_color(skin.muted).child(icon.name()))
            })),
    )
}

fn file_row(index: usize, is_selected: bool, _: &mut Window, cx: &mut App) -> AnyElement {
    let skin = Skin::of(cx);
    let ink = if is_selected { skin.accent } else { skin.muted };

    div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(px(12.0))
        .child(Glyph::new(Icon::Files).colour(ink))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(format!("bracket_with_two_shelves_v{}.gcode", index + 1)),
        )
        .child(
            div()
                .flex_none()
                .font_family(MONO)
                .text_color(skin.muted)
                .child("15.2 g"),
        )
        .into_any_element()
}
