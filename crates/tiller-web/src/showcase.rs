use leptos::prelude::*;
use tiller_client::{
    Action, BarSeries, BedShape, ByHand, CameraSetting, CardRow, CheckRow, Column, CommandLine,
    ConsoleEntry, ConsoleFilters, DashboardCard, Editor, EditorBlank, Endstops, Figure,
    FilamentSensor, FileCell, FileColumn, FileKind, FilePath, FileRow, Film, LightsSetting, Load,
    MachineNote, Notice, OfferedPreset, Onlooker, PartList, PartRow, PowerRow, PresetRow, PrintRow,
    QrCode, QueueRow, Ranked, ReceiverRow, Scale, SensorRow, ServiceRow, ShownCamera, ShownCheck,
    ShownLine, ShownRun, ShownSaving, ShownSetting, ShownThemes, ShownViewer, SpoolCard,
    SpoolChoice, SpoolChoices, SpoolPicker, StripPicture, SurfaceView, Switcher, SwitcherAround,
    ThemeChoice, ThemeRow, TimelapseHead, Tone, Unit, UpdateRow, UpdatesHead, Uploads, Viewer,
    ViewerBlank, Vocabulary,
};
use tiller_theme::BUILT_IN;

use crate::{
    browser::since_the_epoch,
    controls::ActionButton,
    link::expect_link,
    pages::{
        ArrangedCard, BedMap, BedSurface, Blank, ByHandSample, CameraFace, CheckLine, CheckShown,
        Curves, EditorDesk, EndstopList, Eyes, Faces, FilamentLine, FileLine, FilmCard, Filters,
        HeadFace, Inside, KnobLine, LayerControls, LeaveOutList, LegendList, LightsLine, NoteList,
        NothingOpen, OfferedLine, OwnTestLine, Paper, PowerLine, PresetLine, PrintLine, QueueLine,
        ReceiverLine, RunShown, SavingLine, Seen, SendingList, SensorList, ServiceLine,
        SettingLine, SpoolChoiceList, SpoolFace, StripDrawing, ThemeList, ThemeSample, UpdateLine,
        ViewerCanvas,
    },
    parts::{
        bar_chart::BarChart,
        button::{Button, IconButton, Look},
        card::Card,
        changed_lines::ChangedLines,
        choice::Choice,
        command_line::{CommandField, Prompt},
        dialog::Dialog,
        empty::Empty,
        figures::Figures,
        fresh_id,
        glow::Glow,
        icon::{Glyph, Icon},
        list::{List, Row},
        log::Log,
        menu::{Menu, MenuDeed, MenuItem, Popup, PopupMenu},
        number_field::NumberField,
        progress::{Progress, ProgressFigure},
        qr::QrPicture,
        ranking::Ranking,
        slider::Slider,
        switch::Switch,
        tabs::Tabs,
        target_field::TargetField,
        text_field::TextField,
        tick::Tick,
        toast::Toasts,
    },
    switcher::PlaceList,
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

#[component]
pub fn Showcase() -> impl IntoView {
    view! {
        <h1>"Parts"</h1>
        <div class="showcase">
            <Buttons />
            <Switching />
            <Texts />
            <Fields />
            <Choices />
            <Lists />
            <Progresses />
            <Overlays />
            <Statistics />
            <Prints />
            <PartsOfAPlate />
            <Queued />
            <ArrangedCards />
            <FileParts />
            <Checks />
            <SettingUp />
            <OfTheMachine />
            <OfTheUpdates />
            <ConsoleParts />
            <Beds />
            <Timelapses />
            <Cameras />
            <StripsOfLights />
            <Spools />
            <OtherSensors />
            <SettingsParts />
            <Editors />
            <Viewers />
            <Icons />
            <Card title="Empty state">
                <Empty
                    icon=Icon::Files
                    title="No files yet"
                    words="Send one from the slicer, or drop it here."
                >
                    <Button label="Upload" look=Look::Primary on_press=|()| {} />
                </Empty>
            </Card>
        </div>
    }
}

#[component]
fn Buttons() -> impl IntoView {
    let is_open = RwSignal::new(false);

    view! {
        <Card
            title="Buttons"
            tools=|| view! { <IconButton label="Refresh" icon=Icon::Restart on_press=|()| {} /> }
        >
            <div class="cluster">
                <Button label="Plain" on_press=|()| {} />
                <Button label="Primary" look=Look::Primary on_press=|()| {} />
                <Button label="Danger" look=Look::Danger on_press=|()| {} />
                <Button label="Bare" look=Look::Bare on_press=|()| {} />
                <Button label="With an icon" icon=Icon::Restart on_press=|()| {} />
                <Button label="With a colour" glow=[255, 102, 0] on_press=|()| {} />
                <Button
                    label="With more below"
                    expanded=move || Some(is_open.get())
                    on_press=move |()| is_open.update(|is_open| *is_open = !*is_open)
                />
            </div>
            <div class="cluster">
                <Button label="Plain" refused=REFUSED.to_owned() on_press=|()| {} />
                <Button
                    label="Primary"
                    look=Look::Primary
                    refused=REFUSED.to_owned()
                    on_press=|()| {}
                />
                <Button
                    label="Danger"
                    look=Look::Danger
                    refused=REFUSED.to_owned()
                    on_press=|()| {}
                />
                <Button label="Busy" is_busy=true on_press=|()| {} />
                <IconButton
                    label="Close"
                    icon=Icon::Close
                    refused=REFUSED.to_owned()
                    on_press=|()| {}
                />
            </div>
            <div class="cluster">
                <ActionButton action=Action::Pause />
                <ActionButton action=Action::Resume />
                <ActionButton action=Action::Cancel look=Look::Danger />
            </div>
        </Card>
    }
}

#[component]
fn Switching() -> impl IntoView {
    let link = expect_link();
    let switcher = link.read(|session| {
        Switcher::open(SwitcherAround {
            session,
            here: None,
            printers: &[],
        })
    });
    let rows = Signal::stored(switcher.rows().to_vec());
    let groups = Signal::stored(switcher.groups());

    view! {
        <Card title=Switcher::TITLE>
            <PlaceList
                id=fresh_id("places")
                rows
                groups
                reached=Signal::stored(Some(1))
                on_take=|_| {}
            />
        </Card>
    }
}

#[component]
fn Texts() -> impl IntoView {
    let name = RwSignal::new(String::new());

    view! {
        <Card title="Text">
            <TextField
                label="With an example"
                placeholder="215"
                value=name
                on_type=move |text| name.set(text)
            />
            <TextField
                label="With a problem"
                value="PLA \"red\""
                problem="\"PLA \\\"red\\\"\" cannot be put into G-code".to_owned()
                on_type=|_| {}
            />
            <TextField
                label="Secret, with help"
                help="Only if the other program asks for a sign-in."
                value="a-key"
                on_type=|_| {}
                is_secret=true
            />
        </Card>
    }
}

#[component]
fn Fields() -> impl IntoView {
    let target = RwSignal::new(215.0);
    let offset = RwSignal::new(-0.05);
    let fan = RwSignal::new(40.0);
    let enter = move |celsius| {
        target.set(celsius);
        None
    };

    view! {
        <Card title="Numbers">
            <NumberField
                label="Nozzle"
                value=target
                scale=NOZZLE
                unit="°C"
                on_change=move |value| target.set(value)
            />
            <NumberField
                label="Z offset"
                value=offset
                scale=OFFSET
                unit="mm"
                on_change=move |value| offset.set(value)
            />
            <NumberField
                label="Bed"
                value=60.0
                scale=NOZZLE
                unit="°C"
                refused=REFUSED.to_owned()
                on_change=|_| {}
            />
            <div class="cluster">
                <TargetField name="Nozzle" reported=target scale=NOZZLE on_enter=enter />
                <TargetField name="Bed" reported=0.0 scale=NOZZLE on_enter=|_| None />
                <TargetField
                    name="Chamber"
                    reported=45.0
                    scale=NOZZLE
                    refused=REFUSED.to_owned()
                    on_enter=|_| None
                />
            </div>
            <Slider
                label="Part fan"
                value=fan
                scale=PERCENT
                unit="%"
                aside="1240 rpm".to_owned()
                on_release=move |value| {
                    fan.set(value);
                    None
                }
            />
            <Slider
                label="Chamber fan"
                value=70.0
                scale=PERCENT
                unit="%"
                refused="Klipper controls this by itself".to_owned()
                on_release=|_| None
            />
        </Card>
    }
}

#[component]
fn Choices() -> impl IntoView {
    let is_on = RwSignal::new(true);
    let is_off = RwSignal::new(false);
    let selected = RwSignal::new(0);
    let step = RwSignal::new(1);
    let span = RwSignal::new(1);
    let chosen = RwSignal::new("Nothing chosen yet".to_owned());

    let items = [
        ("Rename", Some(Icon::Pencil), None),
        ("Move", None, None),
        ("Print", Some(Icon::Printer), Some(REFUSED)),
        ("Delete", Some(Icon::Bin), None),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (label, icon, refused))| MenuItem {
        label: label.to_owned(),
        icon,
        does: MenuDeed::Choose(index),
        is_current: index == 1,
        refused: refused.map(ToOwned::to_owned),
    })
    .collect::<Vec<_>>();

    view! {
        <Card title="Choices">
            <Choice
                label="Step, mm"
                names=["0.1", "1", "10", "50"].map(str::to_owned).into()
                chosen=step
                on_choose=move |index| step.set(index)
            />
            <Switch label="Filament sensor" is_on on_turn=move |on| is_on.set(on) />
            <Switch label="Light" is_on=is_off on_turn=move |on| is_off.set(on) />
            <Switch
                label="Power"
                is_on=true
                refused=REFUSED.to_owned()
                on_turn=|_| {}
            />
            <div class="cluster">
                <Glow glow=Some([255, 153, 64]) />
                <span>"A light that is on"</span>
                <Glow glow=None />
                <span>"and one that is off"</span>
            </div>
            <Choice
                label="Time"
                names=vec!["7 days".to_owned(), "30 days".to_owned(), "All time".to_owned()]
                chosen=span
                on_choose=move |index| span.set(index)
                is_segmented=true
            />
            <Tabs
                label="Files"
                names=vec!["G-code".to_owned(), "Configuration".to_owned(), "Logs".to_owned()]
                selected
                panel=|index| view! { <p>"Panel " {index + 1}</p> }.into_any()
            />
            <div class="cluster">
                <Menu
                    label="File"
                    class="button"
                    items
                    on_choose=move |index| chosen.set(format!("Chosen: {}", index + 1))
                >
                    <span>"Menu"</span>
                    <Glyph icon=Icon::Down />
                </Menu>
                <span class="quiet">{chosen}</span>
            </div>
        </Card>
    }
}

#[component]
fn Lists() -> impl IntoView {
    let selected = RwSignal::new(0);

    let rows = [
        ("benchy.gcode", "1 h 05 min", "15.2 g"),
        (
            "a_rather_long_name_for_a_bracket_that_holds_two_shelves_v12.gcode",
            "9 h 40 min",
            "212.0 g",
        ),
        ("hook_x4.gcode", "33 min 20 s", "27.3 g"),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (name, time, weight))| {
        view! {
            <Row
                title=name
                icon=Icon::Files
                words=time.to_owned()
                value=weight.to_owned()
                is_selected=move || selected.get() == index
                on_press=move |()| selected.set(index)
            />
        }
    })
    .collect_view();

    view! {
        <Card title="List">
            <List label="Files">
                {rows} <Row title="A row that cannot be pressed" value="48.3 °C".to_owned() />
            </List>
        </Card>
    }
}

#[component]
fn Progresses() -> impl IntoView {
    let bars = [
        (Tone::Quiet, 0.0, "0.0 %"),
        (Tone::Good, 0.42, "42.0 %"),
        (Tone::Warning, 0.42, "42.0 %"),
        (Tone::Danger, 0.8, "80.0 %"),
        (Tone::Good, 1.0, "100.0 %"),
    ]
    .map(|(tone, fraction, shown)| {
        view! {
            <div class="showcase-progress">
                <Progress label="Print" fraction shown tone=Signal::stored(tone) />
                <span class="figures">{shown}</span>
            </div>
        }
    });

    view! {
        <Card title="Progress">
            {bars}
            <div class="showcase-figure">
                <ProgressFigure label="Print" fraction=0.42 shown="42.0 %" />
            </div>
        </Card>
    }
}

#[component]
fn Overlays() -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let is_open = RwSignal::new(false);

    let refuse = move |()| {
        toasts.show(Notice {
            title: "Move X was refused".to_owned(),
            words: "Must home axis first: 260.000 10.000 5.000 [0.000]".to_owned(),
        });
    };

    let tell = move |()| {
        toasts.show_quietly(Notice {
            title: "The time-lapse of benchy.gcode is ready".to_owned(),
            words: "It is on the Time-lapse page.".to_owned(),
        });
    };

    view! {
        <Card title="Dialog and toast">
            <div class="cluster">
                <Button label="Open a dialog" on_press=move |()| is_open.set(true) />
                <Button label="Refuse something" on_press=refuse />
                <Button label="Tell some news" on_press=tell />
            </div>
            <Show when=move || is_open.get()>
                <Dialog title="Delete benchy.gcode?" on_close=move |()| is_open.set(false)>
                    <p>"The file is gone for good."</p>
                    <div class="dialog-buttons">
                        <Button
                            label="Keep it"
                            is_first=true
                            on_press=move |()| is_open.set(false)
                        />
                        <Button
                            label="Delete"
                            look=Look::Danger
                            on_press=move |()| is_open.set(false)
                        />
                    </div>
                </Dialog>
            </Show>
        </Card>
    }
}

#[component]
fn Icons() -> impl IntoView {
    let icons = Icon::ALL
        .iter()
        .map(|&icon| {
            view! {
                <li>
                    <Glyph icon />
                    <span>{format!("{icon:?}")}</span>
                </li>
            }
        })
        .collect_view();

    view! {
        <Card title="Icons">
            <ul class="icon-sheet">{icons}</ul>
        </Card>
    }
}

#[component]
fn Statistics() -> impl IntoView {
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
    let series = BarSeries {
        unit: Unit::Metres,
        grain: "day",
        columns,
    };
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

    view! {
        <Card title="Figures, bars and ranks">
            <Figures figures />
            <BarChart label="Filament" series=series.clone() line=0 />
            <BarChart label="Hours" series=BarSeries { unit: Unit::Hours, ..series } line=1 />
            <BarChart
                label="Nothing"
                series=BarSeries {
                    columns: Vec::new(),
                    ..BarSeries::default()
                }
                line=0
            />
            <Ranking label="Outcomes" ranked />
        </Card>
    }
}

#[component]
fn FileParts() -> impl IntoView {
    let popup = Popup::default();
    let deed = |label: &str, icon, refused: Option<&str>| MenuItem {
        label: label.to_owned(),
        icon: Some(icon),
        does: MenuDeed::Choose(0),
        is_current: false,
        refused: refused.map(str::to_owned),
    };
    let items = vec![
        deed("Print", Icon::Printer, None),
        deed("Download", Icon::Download, None),
        deed("Delete", Icon::Bin, Some("benchy.gcode is being printed")),
    ];

    let mut uploads = Uploads::default();
    let folder = FilePath::default();

    uploads.add(&folder, "bracket.gcode", 14_300_000);

    let done = uploads.add(&folder, "benchy.gcode", 2_400_000);
    let refused = uploads.add(
        &folder,
        "a-name-longer-than-there-is-room-for-in-one-line.gcode",
        9,
    );

    uploads.end(done, Ok(()));
    uploads.end(
        refused,
        Err("File is loaded, upload not permitted".to_owned()),
    );

    let list = uploads.shown(since_the_epoch());
    let line = |name: &str, kind, is_being_printed, outcome| {
        let cell = |column, text: &str, outcome| FileCell {
            column,
            text: text.to_owned(),
            outcome,
        };
        let cells = vec![
            cell(FileColumn::Size, "2.4 MB", None),
            cell(FileColumn::LastPrinted, "Yesterday 18:04", outcome),
        ];
        let row = FileRow {
            path: FilePath::default().join(name).unwrap_or_default(),
            name: name.to_owned(),
            folder: "parts".to_owned(),
            kind,
            picture: None,
            cells,
            in_short: "2.4 MB · Yesterday 18:04".to_owned(),
            is_being_printed,
            in_words: name.to_owned(),
        };

        view! {
            <div class="file" role="listitem" style="--columns:2">
                <span class="file-check"></span>
                <FileLine row href="/parts".to_owned() />
            </div>
        }
    };

    let lines = move || {
        view! {
            <div class="files-shown" role="list">
                {line("Brackets", FileKind::Folder, false, None)}
                {line("benchy.gcode", FileKind::Gcode, true, Some(("Finished", Tone::Good)))}
                {line("printer.cfg", FileKind::Other, false, Some(("Failed", Tone::Danger)))}
            </div>
        }
    };

    view! {
        <Card title="Files">
            <div class="files-table" data-narrow=true>{lines()}</div>
            <div class="showcase-wide">
                <div class="files-table">{lines()}</div>
            </div>
            <SendingList list on_call_off=|_| {} />
            <div class="cluster">
                <button
                    type="button"
                    class="button"
                    on:click=move |event| {
                        popup.open((event.client_x(), event.client_y()), None);
                    }
                >
                    "A menu where it is pressed"
                </button>
            </div>
            <PopupMenu popup label="Deeds" items on_choose=|_| {} />
        </Card>
    }
}

#[component]
fn Checks() -> impl IntoView {
    let checks = ShownCheck::examples()
        .into_iter()
        .map(|shown| view! { <CheckShown shown=Signal::stored(Some(shown)) /> })
        .collect_view();

    view! { <Card title=ShownCheck::TITLE>{checks}</Card> }
}

#[component]
fn Prints() -> impl IntoView {
    let row = |outcome, tone, name: &str| PrintRow {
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
    };
    let rows = [
        row("Printing now", Tone::Good, "benchy.gcode"),
        row(
            "Klipper went away",
            Tone::Danger,
            "a_rather_long_name_for_a_bracket_v12.gcode",
        ),
    ];
    let lines = rows
        .into_iter()
        .enumerate()
        .map(|(index, row)| {
            view! {
                <li style=format!("--at:{index}")>
                    <PrintLine row />
                </li>
            }
        })
        .collect_view();

    view! {
        <Card title="A print of the past">
            <div class="prints" data-narrow=true>
                <ul class="prints-list" style="--row:80px;--rows:2">
                    {lines}
                </ul>
            </div>
        </Card>
    }
}

#[component]
fn PartsOfAPlate() -> impl IntoView {
    let row = |name: &str, is_current, is_left_out, state| PartRow {
        name: name.to_owned(),
        is_current,
        is_left_out,
        state,
        leave_out: Action::ExcludeObject {
            name: name.to_owned(),
        },
        spoken: format!("Leave out {name}"),
    };
    let few = PartList {
        heading: "Parts",
        summary: "3 parts, 1 left out".to_owned(),
        rows: vec![
            row("BENCHY.STL_ID_0_COPY_0", true, false, Some("Printing now")),
            row("BENCHY.STL_ID_0_COPY_1", false, true, Some("Left out")),
            row(
                "a_rather_long_name_of_a_bracket_for_the_shelf_v12.stl_id_3_copy_0",
                false,
                false,
                None,
            ),
        ],
    };
    let many = PartList {
        heading: "Parts",
        summary: "12 parts".to_owned(),
        rows: (1..=12)
            .map(|number| row(&format!("CLIP_{number}"), false, false, None))
            .collect(),
    };

    view! {
        <Card title="Parts of a plate">
            <LeaveOutList list=Signal::stored(Some(few.clone())) />
            <LeaveOutList list=Signal::stored(Some(few)) is_open_at_first=true />
            <LeaveOutList list=Signal::stored(Some(many)) is_open_at_first=true />
        </Card>
    }
}

#[component]
fn Queued() -> impl IntoView {
    let row = |name: &str, count, note, is_being_started| QueueRow {
        id: name.to_owned(),
        file: name.to_owned(),
        name: name.to_owned(),
        folder: "brackets".to_owned(),
        picture: None,
        count,
        time: "3 h 45 min".to_owned(),
        time_each: (count > 1).then(|| "1 h 15 min".to_owned()),
        filament: "37.2 g".to_owned(),
        ends: "≈ 18:35".to_owned(),
        note,
        by: (count > 1 || is_being_started).then(|| "2 by ann, 1 by bob".to_owned()),
        is_being_started,
        in_short: format!("×{count} · 3 h 45 min · 37.2 g · done ≈ 18:35"),
        in_words: name.to_owned(),
    };
    let rows = [
        (row("bracket.gcode", 1, Some("Being started"), true), false),
        (row("benchy.gcode", 3, None, false), false),
        (
            row("a_rather_long_name_for_a_clip_v12.gcode", 1, None, false),
            true,
        ),
    ];

    let lines = move || {
        rows.clone()
            .into_iter()
            .enumerate()
            .map(|(index, (row, is_dragged))| {
                let reason = row
                    .is_being_started
                    .then(|| "bracket.gcode is being started".to_owned());
                let refused = Signal::stored([reason.clone(), reason]);
                let row = Signal::stored(row);

                view! {
                    <div
                        class="file"
                        role="listitem"
                        style=format!("--at:{index};--by:-18px")
                        data-dragged=is_dragged
                        aria-selected=if index == 1 { "true" } else { "false" }
                    >
                        <QueueLine row refused on_count=|_| {} on_deeds=|_| {} />
                    </div>
                }
            })
            .collect_view()
    };

    view! {
        <Card title="What is lined up">
            <div class="queue-table files-table" data-narrow=true>
                <div class="files-list" role="list" style="--row:72px;--rows:3">
                    {lines()}
                </div>
            </div>
            <div class="showcase-wide">
                <div class="queue-table files-table">
                    <div class="files-list" role="list" style="--row:56px;--rows:3">
                        {lines()}
                    </div>
                </div>
            </div>
        </Card>
    }
}

#[component]
fn ArrangedCards() -> impl IntoView {
    let [print, hidden, refused] = CardRow::examples();
    let held = hidden.clone();
    let line = |row: CardRow, held_by| view! { <ArrangedCard row=Signal::stored(row) held_by=Signal::stored(held_by) on_deed=|_| {} /> };

    view! {
        <Card title="Cards of the dashboard being arranged">
            <div class="arranged-list">
                {line(print, None)} {line(hidden, None)} {line(refused, None)}
                {line(held, Some((12.0, -18.0)))}
                <div class="arranged-gap" style="--gap:1" />
            </div>
        </Card>
    }
}

#[component]
fn SettingUp() -> impl IntoView {
    let is_on = RwSignal::new(true);

    view! {
        <Card title="Setting something up">
            <div class="ticks">
                <Tick
                    label="Add [pause_resume] to printer.cfg."
                    is_on
                    on_tick=move |now| is_on.set(now)
                />
                <Tick
                    label="Replace tiller-purge.cfg."
                    is_on=false
                    note="You are asked once more before this is done.".to_owned()
                    on_tick=|_| {}
                />
                <Tick
                    label="Add [display_status] to printer.cfg."
                    is_on=false
                    refused="Not possible: printer.cfg cannot be written.".to_owned()
                    on_tick=|_| {}
                />
            </div>
            <ChangedLines
                label="Lines that change in printer.cfg"
                lines=Signal::stored(ShownLine::examples())
            />
        </Card>
    }
}

#[component]
fn OfTheMachine() -> impl IntoView {
    let services = ServiceRow::examples()
        .into_iter()
        .map(|row| {
            view! {
                <ServiceLine row=Signal::stored(Some(row))>
                    <Button label="Restart" on_press=|()| {} />
                    <Button label="Stop" refused=REFUSED.to_owned() on_press=|()| {} />
                </ServiceLine>
            }
        })
        .collect_view();
    let devices = PowerRow::examples()
        .into_iter()
        .map(|row| {
            let refused = row.about.contains("locked").then(|| REFUSED.to_owned());

            view! {
                <PowerLine row=Signal::stored(Some(row)) refused on_turn=|_| {} />
            }
        })
        .collect_view();

    view! {
        <Card title="The machine">
            <NoteList notes=Signal::stored(MachineNote::examples()) />
            <Curves load=Signal::stored(Some(Load::example())) />
            <ul class="machine-rows">{services}</ul>
            <ul class="power-rows">{devices}</ul>
            <EndstopList asked=Signal::stored(Some(Endstops::example())) />
        </Card>
    }
}

#[component]
fn OtherSensors() -> impl IntoView {
    let filament = FilamentSensor::examples()
        .into_iter()
        .map(|sensor| {
            let refused = (!sensor.is_enabled).then(|| REFUSED.to_owned());

            view! {
                <FilamentLine
                    sensor=Signal::stored(Some(sensor))
                    refused
                    on_turn=|_| None
                />
            }
        })
        .collect_view();

    view! {
        <Card title=DashboardCard::Temperatures.title()>
            <SensorList rows=Signal::stored(SensorRow::examples()) />
            <ul class="filaments" aria-label=FilamentSensor::TITLE>
                {filament}
            </ul>
        </Card>
    }
}

#[component]
fn OfTheUpdates() -> impl IntoView {
    let programs = UpdateRow::examples()
        .into_iter()
        .map(|row| {
            let is_open = row.name == "klipper";

            view! { <UpdateLine row=Signal::stored(row) is_open /> }
        })
        .collect_view();
    let runs = ShownRun::examples()
        .into_iter()
        .map(|run| view! { <RunShown run=Signal::stored(Some(run)) /> })
        .collect_view();

    view! {
        <Card title=UpdatesHead::TITLE>
            {runs} <ul class="machine-rows updates">{programs}</ul>
        </Card>
    }
}

#[component]
fn ConsoleParts() -> impl IntoView {
    let line = RwSignal::new(CommandLine::default());
    let chosen = RwSignal::new(ConsoleFilters::default());
    let said = RwSignal::new(ConsoleEntry::EXAMPLES.map(str::to_owned).to_vec());

    let prompt = Prompt::new(line, Vocabulary::example, move |script: String| {
        said.update(|said| said.push(format!("{}{script}", ConsoleEntry::EXAMPLE_OF_A_COMMAND)));
        true
    });
    let entry = move |serial: u64| {
        let said = said.read();
        let line = said.get(usize::try_from(serial).ok()?)?;

        Some(ConsoleEntry::example(serial, since_the_epoch(), line))
    };
    let shown = Memo::new(move |_| {
        (0..)
            .take(said.read().len())
            .filter(|&serial| entry(serial).is_some_and(|entry| chosen.get().show(&entry)))
            .collect::<Vec<u64>>()
    });

    view! {
        <Card title="Console">
            <Filters filters=chosen />
            <div class="showcase-log">
                <Log
                    label="Console"
                    shown
                    entry
                    on_reuse=move |text: String| prompt.reuse(&text)
                />
            </div>
            <CommandField prompt />
        </Card>
    }
}

#[component]
fn Beds() -> impl IntoView {
    let surfaces = BedShape::examples()
        .into_iter()
        .map(|(name, shape)| {
            let looked_at = RwSignal::new(SurfaceView::default());

            view! {
                <Card title=name>
                    <BedSurface shape=shape.clone() looked_at />
                    <BedMap shape />
                </Card>
            }
        })
        .collect_view();

    view! {
        <Card title=ByHand::TITLE>
            <ByHandSample shown=ByHand::example_active() />
        </Card>
        <Card title="Manual Z probe, idle">
            <ByHandSample shown=ByHand::example_idle() />
        </Card>
        {surfaces}
    }
}

#[component]
fn Viewers() -> impl IntoView {
    let link = expect_link();
    let open = Viewer::examples()
        .into_iter()
        .map(|(name, viewer)| {
            let seen = Seen {
                link,
                viewer: RwSignal::new(viewer),
            };
            let shown = seen.follow(ShownViewer::of);
            let in_words = Memo::new(move |_| {
                shown
                    .read()
                    .as_ref()
                    .map_or_default(|shown| shown.in_words.clone())
            });

            view! {
                <Card title=name>
                    <Faces seen />
                    <ViewerCanvas seen in_words keys="" />
                    <LayerControls seen shown />
                    <LegendList seen shown />
                </Card>
            }
        })
        .collect_view();
    let blanks = ViewerBlank::examples()
        .into_iter()
        .map(|blank| view! { <NothingOpen blank on_load=|_| {} on_call_off=|()| {} /> })
        .collect_view();

    view! {
        {open}
        <Card title="A viewer without a file">{blanks}</Card>
    }
}

#[component]
fn Timelapses() -> impl IntoView {
    let heads = TimelapseHead::examples()
        .into_iter()
        .map(|head| {
            view! {
                <Card title="A time-lapse">
                    <HeadFace head=Some(head) />
                </Card>
            }
        })
        .collect_view();
    let settings = ShownSetting::examples()
        .into_iter()
        .map(|setting| view! { <SettingLine setting=Some(setting) on_change=|_| {} /> })
        .collect_view();
    let films = Film::examples()
        .into_iter()
        .map(|film| {
            view! {
                <li>
                    <FilmCard film on_play=|_| {} on_download=|_| {} />
                </li>
            }
        })
        .collect_view();

    view! {
        {heads}
        <Card title="Settings of a time-lapse">{settings}</Card>
        <Card title="Videos">
            <ul class="films">{films}</ul>
        </Card>
    }
}

#[component]
fn CameraFaces() -> impl IntoView {
    provide_context(Eyes::of(Onlooker::default(), Signal::stored(false)));

    ShownCamera::examples()
        .into_iter()
        .map(|camera| {
            view! {
                <Card title=camera.name.clone()>
                    <CameraFace camera=Some(camera) />
                </Card>
            }
        })
        .collect_view()
}

#[component]
fn Cameras() -> impl IntoView {
    let knobs = CameraSetting::examples()
        .into_iter()
        .map(|setting| view! { <KnobLine setting=Some(setting) on_change=|_| None /> })
        .collect_view();

    view! {
        <CameraFaces />
        <Card title="Settings of a camera">{knobs}</Card>
    }
}

#[component]
fn StripsOfLights() -> impl IntoView {
    let picture = |lights| Signal::stored(StripPicture::for_show(lights));

    view! {
        <Card title="Strips of lights">
            <StripDrawing picture=picture(12) />
            <StripDrawing picture=picture(300) />
            <div class="lights-settings">
                {LightsSetting::for_show()
                    .into_iter()
                    .map(|setting| {
                        view! { <LightsLine setting=Signal::stored(Some(setting)) on_change=|_| {} /> }
                    })
                    .collect_view()}
            </div>
        </Card>
    }
}

#[component]
fn Spools() -> impl IntoView {
    let faces = SpoolCard::examples()
        .into_iter()
        .map(|card| {
            view! {
                <Card title=DashboardCard::Spool.title()>
                    <SpoolFace card=Signal::stored(card) on_try_again=|()| {} />
                </Card>
            }
        })
        .collect_view();
    let choices = SpoolChoices {
        rows: SpoolChoice::examples().into(),
        words: Some("No spool is about “petg”".to_owned()),
        can_try_again: false,
        refused: None,
    };

    view! {
        {faces}
        <Card title=SpoolPicker::TITLE>
            <SpoolChoiceList
                choices=Signal::stored(choices)
                on_choose=|_| {}
                on_try_again=|()| {}
            />
        </Card>
    }
}

#[component]
fn Editors() -> impl IntoView {
    let link = expect_link();

    let editors = Editor::examples()
        .into_iter()
        .map(|(title, editor)| {
            let paper = Paper::on(EditorDesk::over(link, editor));

            view! {
                <Card title>
                    <div class="editor">
                        <Inside paper />
                    </div>
                </Card>
            }
        })
        .collect_view();
    let blanks = EditorBlank::examples()
        .map(|blank| view! { <Blank blank=Some(blank) on_again=|()| {} /> })
        .collect_view();
    let savings = ShownSaving::examples()
        .map(|saving| view! { <SavingLine saving=Some(saving) /> })
        .collect_view();
    let checks = link
        .read(CheckRow::all)
        .into_iter()
        .take(2)
        .zip([None, Some(REFUSED.to_owned())])
        .map(|(row, refused)| {
            view! {
                <CheckLine
                    title=row.title
                    about=row.about
                    is_on=row.is_on
                    refused
                    on_turn=|_| None
                />
            }
        })
        .collect_view();

    view! {
        {editors}
        <Card title="No text to edit">{blanks}</Card>
        <Card title="Saving a text">{savings}</Card>
        <Card title="Checks">
            <ul class="checks">{checks}</ul>
            <ul class="machine-rows">
                <OwnTestLine title="Nozzle at most 260 °C".to_owned() on_delete=|()| {} />
            </ul>
        </Card>
    }
}

#[component]
fn SettingsParts() -> impl IntoView {
    let look = RwSignal::new(tiller_client::Look::default());
    let themes = move || ShownThemes::of(None, &look.read(), false).rows;
    let pick = move |row: ThemeRow| {
        look.update(|look| {
            look.choose(ThemeChoice::One, false);
            look.pick(&row.id, &row.theme);
        });
    };

    let refused = move || {
        let mut rows = themes().split_off(BUILT_IN.len() - 1);

        for row in &mut rows {
            row.faint = Some("Some of it is hard to read");
        }

        rows
    };

    let samples = BUILT_IN
        .map(|theme| view! { <ThemeSample theme=Some(theme.theme()) /> })
        .collect_view();
    let presets = PresetRow::examples()
        .into_iter()
        .zip([None, Some(REFUSED.to_owned())])
        .map(
            |(row, refused)| view! { <PresetLine row refused on_edit=|()| {} on_delete=|()| {} /> },
        )
        .collect_view();

    view! {
        <Card title="Themes to pick">
            <ThemeList rows=Signal::derive(themes) refused=None on_pick=pick on_deed=|_| {} />
            <ThemeList
                rows=Signal::derive(refused)
                refused=REFUSED.to_owned()
                on_pick=|_| {}
                on_deed=|_| {}
            />
        </Card>
        <Card title="A theme tried on">{samples}</Card>
        <Card title="Temperature presets">
            <ul class="machine-rows">{presets} <OfferedLine offered=OfferedPreset::example() /></ul>
        </Card>
        <Card title="Notices">
            <ul class="machine-rows receivers">
                <ReceiverLine
                    row=Signal::stored(ReceiverRow::example())
                    on_switch=Callback::new(|_| None)
                    on_test=|()| {}
                    on_change=|()| {}
                    on_remove=|()| {}
                />
            </ul>
            {QrCode::example()
                .map(|code| view! { <QrPicture code label="An example of a QR code" /> })}
        </Card>
    }
}

#[cfg(test)]
mod tests {
    use leptos::prelude::*;
    use serde_json::json;
    use tiller_client::{Onlooker, ShownCamera};

    use super::CameraFaces;
    use crate::{bench::Bench, pages::Eyes};

    #[test]
    fn the_showcase_cameras_rest_and_ask_for_no_picture() {
        let _it_may_be_there_already = any_spawner::Executor::init_futures_executor();
        let bench = Bench::with(json!({}));

        provide_context(bench.link);
        provide_context(Eyes::of(Onlooker::default(), Signal::stored(true)));

        let html = view! { <CameraFaces /> }.to_html();

        assert!(html.contains(ShownCamera::RESTS), "{html}");
        assert!(!html.contains("<img"), "{html}");
        assert!(!html.contains("/nowhere"), "{html}");
    }
}
