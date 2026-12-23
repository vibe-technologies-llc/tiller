use std::{fs, path::Path};

use proptest::{
    collection::vec,
    prelude::*,
    sample::select,
    string::{RegexGeneratorStrategy, string_regex},
};

const NAMES: [&str; 36] = [
    "G1",
    "g1",
    "G01",
    "G0",
    "G28",
    "g92",
    "G20",
    "G29",
    "G1.5",
    "M104",
    "m190",
    "M106",
    "M117",
    "m118",
    "M23",
    "M862.3",
    "M0.",
    "T0",
    "t1",
    "O31",
    "set_fan_speed",
    "SET_PIN",
    "Set_Led",
    "RESPOND",
    "ECHO",
    "my_macro",
    "PRINT_START",
    "EXCLUDE_OBJECT_DEFINE",
    "TMC2209_X",
    "N12 G1",
    "n3",
    "N4 SET_PIN",
    "_HIDDEN",
    "#",
    "ß1",
    "-",
];

const WORDS: [&str; 44] = [
    "X10",
    "x 10.50",
    "Y-.5",
    "Z+3",
    "E1e3",
    "F750",
    "X",
    "XY",
    "X1..2",
    "S0060",
    "s",
    "P\"MK3\"",
    "*71",
    "* 71",
    "FAN=x",
    "fan=\"a  b\"",
    "SPEED=0.5",
    "speed=",
    "PIN='it is' ",
    "VALUE=1",
    "value = 1",
    "MSG=\"a;b # c\"",
    "MSG=\"open",
    "MSG=a\\ b",
    "MSG=a\\",
    "MSG=\"a\\\"b\"",
    "LOOSE",
    "NAME=cube.stl",
    "POLYGON=[[1,2],[3,4]]",
    "RED=.5",
    "A=\"\"",
    "=",
    "\"",
    "'",
    "\\",
    "%",
    "50%",
    "é",
    "\u{a0}",
    "\u{0}",
    "\u{1}",
    "\u{2}",
    "\u{7f}",
    "\u{b}",
];

const GAPS: [&str; 7] = ["", " ", " ", "  ", "\t", "   ", "\u{c}"];

const COMMENTS: [&str; 22] = [
    "",
    "",
    "",
    "",
    ";",
    "; note",
    ";note  ",
    "# note",
    ";TYPE:External perimeter",
    ";LAYER:4",
    ";LAYER_CHANGE",
    "; printing object cube id:0 copy 0",
    "; thumbnail begin 32x32 12",
    "; iVBORw0KGgo=",
    "; thumbnail end",
    "; layer_height = 0.2",
    ";MESH:cube.stl",
    "; a ; b",
    "; {x}",
    "; *5",
    "*5",
    "; é",
];

const ENDINGS: [&str; 5] = ["\n", "\r\n", "", "  \n", " \r"];

const TEMPLATES: [(&str, &str); 11] = [
    ("{x}", "7"),
    ("{ speed * 60 }", "600"),
    ("{\"a b\"}", "a b"),
    ("{'}'}", "}"),
    ("{params.S|default(5)|float}", "5.0"),
    ("{% if x %}", ""),
    ("{%- else -%}", ""),
    ("{% endif %}", ""),
    ("{% set a = {'b': 1} %}", ""),
    ("X{x}", "X7"),
    ("VALUE={ x }", "VALUE=7"),
];

pub fn fixtures() -> Vec<(String, Vec<u8>)> {
    let mut found: Vec<_> = fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures"))
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            let name = entry.file_name().into_string().unwrap();

            (name, fs::read(entry.path()).unwrap())
        })
        .collect();

    found.sort();
    found
}

pub fn rendered(line: &str) -> String {
    TEMPLATES
        .iter()
        .filter(|(template, _)| template.starts_with('{'))
        .fold(line.to_owned(), |line, (template, value)| {
            line.replace(template, value)
        })
}

fn joined(
    first: impl Strategy<Value = String> + 'static,
    words: Vec<&'static str>,
) -> BoxedStrategy<String> {
    (
        select(&GAPS[..]),
        first,
        vec((select(&GAPS[..]), select(words)), 0..6),
        select(&GAPS[..]),
        select(&COMMENTS[..]),
        select(&ENDINGS[..]),
    )
        .prop_map(|(indentation, name, words, gap, comment, ending)| {
            let words: String = words
                .into_iter()
                .flat_map(|(gap, word)| [gap, word])
                .collect();

            format!("{indentation}{name}{words}{gap}{comment}{ending}")
        })
        .boxed()
}

pub fn text(pattern: &str) -> RegexGeneratorStrategy<String> {
    string_regex(pattern).unwrap()
}

pub fn line() -> impl Strategy<Value = String> {
    let name = prop_oneof![
        8 => select(&NAMES[..]).prop_map(str::to_owned),
        1 => Just(String::new()),
        1 => text("[ -~]{0,12}"),
    ];

    prop_oneof![
        12 => joined(name, WORDS.to_vec()),
        1 => text("[ \t]{0,3}\r?\n"),
        1 => text("[A-Z0-9_ =;#*\"'\\\\.{}%]{0,24}\n"),
        1 => text("\\PC{0,24}\n"),
    ]
}

pub fn line_of_a_macro() -> impl Strategy<Value = String> {
    let templates = || TEMPLATES.iter().map(|(template, _)| *template);

    let name = prop_oneof![
        4 => select(&NAMES[..]),
        1 => select(templates().collect::<Vec<_>>()),
    ]
    .prop_map(str::to_owned);

    let words = WORDS.iter().copied().chain(templates()).chain(templates());

    joined(name, words.collect())
}

pub fn line_of_a_macro_as_somebody_types_it() -> impl Strategy<Value = String> {
    let pieces = [
        "{", "}", "{%", "%}", "{{", "\"", "'", "\\\"", "(", " ", "x", "G1", "X", "5", ";", "#", "=",
    ];

    vec(select(pieces.to_vec()), 0..16).prop_map(|pieces| pieces.concat() + "\n")
}
