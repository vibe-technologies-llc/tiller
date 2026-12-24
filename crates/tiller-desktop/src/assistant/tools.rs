mod schema;

use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};

use self::schema::{
    a_choice, a_count, a_number, a_text, an_object, printer_optional, printer_required,
    printer_to_stop,
};

macro_rules! tools {
    ($($tool:ident = $name:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Tool {
            $($tool,)*
        }

        impl Tool {
            pub const ALL: &[Self] = &[$(Self::$tool,)*];

            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$tool => $name,)*
                }
            }
        }
    };
}

tools! {
    ListPrinters = "list_printers",
    GetPrinterState = "get_printer_state",
    GetTemperatures = "get_temperatures",
    ReadConsole = "read_console",
    GetPrintHistory = "get_print_history",
    GetPrintTotals = "get_print_totals",
    ListFiles = "list_files",
    GetFileDetails = "get_file_details",
    CheckFile = "check_file",
    ReadFile = "read_file",
    GetBedMesh = "get_bed_mesh",
    ListMacros = "list_macros",
    ExplainGcode = "explain_gcode",
    SearchGcodeReference = "search_gcode_reference",
    PausePrint = "pause_print",
    ResumePrint = "resume_print",
    CancelPrint = "cancel_print",
    StartPrint = "start_print",
    SetTemperature = "set_temperature",
    Preheat = "preheat",
    Home = "home",
    RunMacro = "run_macro",
    WriteFile = "write_file",
    RunGcode = "run_gcode",
    EmergencyStop = "emergency_stop",
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Reading,
    Asking,
    Stopping,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    ListPrinters,
    Look { printer: Option<String>, at: Look },
    Act { printer: String, deed: Deed },
    Stop { printer: Option<String> },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    State,
    Temperatures {
        minutes: usize,
    },
    Console {
        count: usize,
        before: Option<u64>,
    },
    History {
        start: u32,
        count: u32,
    },
    Totals,
    Files {
        root: Root,
        containing: String,
        start: usize,
        count: usize,
    },
    Details {
        file: String,
    },
    Check {
        file: String,
        start: usize,
        count: usize,
    },
    File {
        root: Root,
        file: String,
        from_byte: u64,
        bytes: usize,
    },
    Mesh,
    Macros {
        containing: String,
        start: usize,
        count: usize,
    },
    Explain(String),
    Search(String),
}

impl Look {
    pub fn needs_everything(&self) -> bool {
        matches!(
            self,
            Self::Temperatures { .. } | Self::Console { .. } | Self::Mesh | Self::Macros { .. }
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Deed {
    Pause,
    Resume,
    Cancel,
    Start {
        file: String,
    },
    SetTemperature {
        heater: String,
        celsius: f64,
    },
    Preheat {
        nozzle: Option<f64>,
        bed: Option<f64>,
    },
    Home {
        axes: Axes,
    },
    RunMacro {
        name: String,
        parameters: Vec<(String, String)>,
    },
    WriteFile {
        root: Root,
        path: String,
        text: String,
    },
    RunGcode {
        text: String,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Root {
    #[default]
    Gcodes,
    Config,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axes {
    #[default]
    All,
    X,
    Y,
    Z,
}

impl Root {
    pub fn name(self) -> &'static str {
        match self {
            Self::Gcodes => "gcodes",
            Self::Config => "config",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfAPrinter {
    printer: Option<String>,
}

#[derive(Deserialize)]
struct StopWhateverElseIsSaid {
    printer: Option<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ToAPrinter {
    printer: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TemperaturesOf {
    printer: Option<String>,
    minutes: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConsoleOf {
    printer: Option<String>,
    count: Option<usize>,
    before: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoryOf {
    printer: Option<String>,
    start: Option<u32>,
    count: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FilesOf {
    printer: Option<String>,
    #[serde(default)]
    root: Root,
    #[serde(default)]
    containing: String,
    #[serde(default)]
    start: usize,
    count: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DetailsOf {
    printer: Option<String>,
    file: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckOf {
    printer: Option<String>,
    file: String,
    #[serde(default)]
    start: usize,
    count: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileOf {
    printer: Option<String>,
    #[serde(default)]
    root: Root,
    file: String,
    #[serde(default)]
    from_byte: u64,
    bytes: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MacrosOf {
    printer: Option<String>,
    #[serde(default)]
    containing: String,
    #[serde(default)]
    start: usize,
    count: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    printer: Option<String>,
    gcode: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Searched {
    printer: Option<String>,
    words: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartOn {
    printer: String,
    file: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HeatOn {
    printer: String,
    heater: String,
    celsius: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreheatOn {
    printer: String,
    nozzle_celsius: Option<f64>,
    bed_celsius: Option<f64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HomeOn {
    printer: String,
    #[serde(default)]
    axes: Axes,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MacroOn {
    printer: String,
    name: String,
    #[serde(default)]
    parameters: Map<String, Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WriteOn {
    printer: String,
    root: Root,
    path: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GcodeOn {
    printer: String,
    gcode: String,
}

const CONSOLE_LINES: usize = 50;
const MOST_CONSOLE_LINES: usize = 200;
const MINUTES: usize = 5;
const MOST_MINUTES: usize = 20;
const JOBS: u32 = 10;
const MOST_JOBS: u32 = 50;
const FILES: usize = 40;
const MOST_FILES: usize = 100;
const FINDINGS: usize = 20;
const MOST_FINDINGS: usize = 40;
const MACROS: usize = 40;
const MOST_MACROS: usize = 100;
pub const PIECE_OF_A_FILE: usize = 8 * 1024;
pub const LARGEST_PIECE_OF_A_FILE: usize = 16 * 1024;

const LONGEST_EXPLAINED: usize = 2_000;

impl Tool {
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|tool| tool.name() == name)
    }

    pub fn kind(self) -> Kind {
        match self {
            Self::ListPrinters
            | Self::GetPrinterState
            | Self::GetTemperatures
            | Self::ReadConsole
            | Self::GetPrintHistory
            | Self::GetPrintTotals
            | Self::ListFiles
            | Self::GetFileDetails
            | Self::CheckFile
            | Self::ReadFile
            | Self::GetBedMesh
            | Self::ListMacros
            | Self::ExplainGcode
            | Self::SearchGcodeReference => Kind::Reading,

            Self::PausePrint
            | Self::ResumePrint
            | Self::CancelPrint
            | Self::StartPrint
            | Self::SetTemperature
            | Self::Preheat
            | Self::Home
            | Self::RunMacro
            | Self::WriteFile
            | Self::RunGcode => Kind::Asking,

            Self::EmergencyStop => Kind::Stopping,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::ListPrinters => "List the printers",
            Self::GetPrinterState => "Look at the printer",
            Self::GetTemperatures => "Read the temperatures",
            Self::ReadConsole => "Read the console",
            Self::GetPrintHistory => "Read the print history",
            Self::GetPrintTotals => "Read the totals",
            Self::ListFiles => "List files",
            Self::GetFileDetails => "Read the details of a print file",
            Self::CheckFile => "Check a print file",
            Self::ReadFile => "Read a file",
            Self::GetBedMesh => "Read the bed mesh",
            Self::ListMacros => "List the macros",
            Self::ExplainGcode => "Explain G-code",
            Self::SearchGcodeReference => "Search the G-code reference",
            Self::PausePrint => "Pause the print",
            Self::ResumePrint => "Resume the print",
            Self::CancelPrint => "Cancel the print",
            Self::StartPrint => "Start a print",
            Self::SetTemperature => "Set a temperature",
            Self::Preheat => "Preheat",
            Self::Home => "Home",
            Self::RunMacro => "Run a macro",
            Self::WriteFile => "Write a file",
            Self::RunGcode => "Run G-code",
            Self::EmergencyStop => "Emergency stop",
        }
    }

    #[allow(clippy::too_many_lines)]
    fn description(self) -> &'static str {
        match self {
            Self::ListPrinters => {
                "Names the printers tiller knows and lets you see, what you may do with each, and \
                 which one is open in its window. Start here. Every other tool takes one of these \
                 names as it stands, whichever printer is open. Printers with the same name get \
                 a number: ask the person which one they mean."
            }

            Self::GetPrinterState => {
                "Tells how the printer is right now: whether Klipper runs, its error in full, the \
                 print with its file, progress and time left, position in mm, speed and flow in \
                 percent, filament sensors, and the warnings of Klipper and the server. The first \
                 thing to read for any question about a printer. It is a moment, not a feed: call \
                 it again when time has passed."
            }

            Self::GetTemperatures => {
                "Gives every heater and temperature sensor in degrees Celsius: now, the target, \
                 the limits, and the last minutes as a short series, oldest first. Use it for \
                 heating problems, for thermal shutdowns, or to see whether something is still \
                 warming up. `other_sensors` are those beside Klipper, each value in its own unit."
            }

            Self::ReadConsole => {
                "Reads the end of Klipper's console, oldest line first: commands, answers, and \
                 errors, each with its time. Use it to learn what happened just before a problem. \
                 For earlier lines pass the returned `earlier_before` as `before`."
            }

            Self::GetPrintHistory => {
                "Lists past prints, newest first: file, how it ended, when, durations in seconds, \
                 filament in mm. Use it to see whether a file has printed before or how often \
                 prints fail. Pages with `start` and `count`."
            }

            Self::GetPrintTotals => {
                "Gives the totals over all prints: how many, time in seconds, filament in mm."
            }

            Self::ListFiles => {
                "Lists files with size in bytes and time of change, newest first. Root `gcodes` \
                 holds what can be printed, `config` Klipper's configuration. Narrow it with \
                 `containing`, page with `start` and `count`. It does not read them."
            }

            Self::GetFileDetails => {
                "Gives what the slicer wrote into a print file (temperatures, nozzle, heights in \
                 mm, filament, estimated time) beside what the printer can do, with what does \
                 not fit named. Use it before suggesting to start a file. It cannot tell whether \
                 the bed is clear or which filament is loaded: ask the person."
            }

            Self::CheckFile => {
                "Gives what tiller's own check found in a print file for this printer, worst \
                 first: lines Klipper would refuse and moves, heat or filament that could do \
                 harm, each with its line number, how often, why and what would mend it, then \
                 what was looked at and what was not. A file not checked yet is awaited for some \
                 seconds; if `standing` is still not `checked`, tell the person or call again \
                 later. Use it with get_file_details before suggesting to start a file. Finding \
                 nothing is no promise that the print goes well. To see a line, pass its \
                 `first_line_begins_at_byte` to read_file. Pages with `start` and `count`. \
                 Nothing is run or changed."
            }

            Self::ReadFile => {
                "Reads a piece of a G-code or configuration file as text, in whole lines, from a \
                 byte offset. For the next piece pass the returned `next_byte` as `from_byte`. \
                 G-code files are long: read the start for the settings and the first commands \
                 rather than everything. Passwords and keys in it are left out."
            }

            Self::GetBedMesh => {
                "Gives the bed mesh that is loaded: its area in mm and the probed heights in mm, \
                 rows from front to back, points from left to right, with the lowest and highest. \
                 Use it for first layer problems. It does not probe."
            }

            Self::ListMacros => {
                "Lists the macros of the printer with their parameters, defaults and descriptions. \
                 Read it before run_macro, since only names from here can be run."
            }

            Self::ExplainGcode => {
                "Explains lines of G-code or Klipper commands word by word, by tiller's own \
                 reference: what each does, its parameters with units, and whether Klipper takes \
                 it at all. Better than memory, since Klipper differs from Marlin. Knows the macros of the \
                 printer that is named. Nothing is run."
            }

            Self::SearchGcodeReference => {
                "Finds Klipper commands and the printer's own macros by what they do, in plain \
                 words such as `turn the fan off`. Gives name, summary and an example. Nothing is \
                 run."
            }

            Self::PausePrint => {
                "Pauses the print that is running. Asks the person in tiller's window first and \
                 waits for the answer, up to a minute. For danger use emergency_stop instead."
            }

            Self::ResumePrint => {
                "Resumes the paused print. Asks the person in tiller's window first and waits for \
                 the answer, up to a minute. Find out why it was paused before you suggest this."
            }

            Self::CancelPrint => {
                "Ends the print for good; it cannot be taken up again. Asks the person in \
                 tiller's window first and waits for the answer, up to a minute."
            }

            Self::StartPrint => {
                "Starts printing a file from the root `gcodes`. The printer heats and moves at \
                 once. Asks the person in tiller's window first and waits for the answer, up to a \
                 minute. Read get_file_details and check_file before, and only suggest it if the file fits."
            }

            Self::SetTemperature => {
                "Sets the target of one heater in degrees Celsius; 0 switches it off. Takes a \
                 heater's `object` name from get_temperatures, and nothing beyond the printer's \
                 own limits. Does not wait until it is warm. Asks the person in tiller's window \
                 first and waits for the answer, up to a minute."
            }

            Self::Preheat => {
                "Sets the nozzle, the bed or both to a temperature in degrees Celsius, in one \
                 question. Does not wait until they are warm. Asks the person in tiller's window \
                 first and waits for the answer, up to a minute."
            }

            Self::Home => {
                "Homes all axes or one: the head moves until it finds the ends of its way. \
                 Refused during a print. Asks the person in tiller's window first and waits for \
                 the answer, up to a minute."
            }

            Self::RunMacro => {
                "Runs one macro of the printer, by a name from list_macros, with values for its \
                 parameters. Asks the person in tiller's window first, who sees what the macro \
                 does, and waits for the answer, up to a minute. Macros that save the \
                 configuration, restart Klipper, switch power or raise limits are refused."
            }

            Self::WriteFile => {
                "Writes a new text file: G-code into the root `gcodes`, or macros into `config`. \
                 Never replaces a file that exists. In `config` only [gcode_macro …] sections are \
                 taken, and they do nothing until the person includes the file and restarts \
                 Klipper. Needs the person's separate permission for G-code as text. Asks in \
                 tiller's window first, where the whole text is shown, and waits for the answer, \
                 up to a minute."
            }

            Self::RunGcode => {
                "Sends lines of G-code to Klipper as they are, while nothing prints. Only for what \
                 no other tool does: prefer those. Needs the person's separate permission for \
                 G-code as text. Asks in tiller's window first, where every line is shown, and \
                 waits for the answer, up to a minute."
            }

            Self::EmergencyStop => {
                "Stops the printer at once: heaters and motors go off, and the print is lost. Use \
                 it only when there is danger to people or the machine right now, such as fire, \
                 smoke, a crash or a heater out of control, or when the person tells you to. The \
                 one tool that acts without asking anybody. Name the printer: with several, \
                 nothing is stopped until it is clear which one. Not for ending or pausing a print. \
                 Afterwards a person has to restart Klipper."
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    fn schema(self) -> Value {
        match self {
            Self::ListPrinters => an_object(&[], &[]),

            Self::GetPrinterState | Self::GetPrintTotals | Self::GetBedMesh => {
                an_object(&[], &[printer_optional()])
            }

            Self::GetTemperatures => an_object(
                &[],
                &[
                    printer_optional(),
                    (
                        "minutes",
                        a_count("How far back the series goes.", 1, MOST_MINUTES, MINUTES),
                    ),
                ],
            ),

            Self::ReadConsole => an_object(
                &[],
                &[
                    printer_optional(),
                    (
                        "count",
                        a_count("How many lines.", 1, MOST_CONSOLE_LINES, CONSOLE_LINES),
                    ),
                    (
                        "before",
                        json!({
                            "type": "integer",
                            "minimum": 0,
                            "description": "Only lines before this one, by the number an earlier answer gave as `earlier_before`."
                        }),
                    ),
                ],
            ),

            Self::GetPrintHistory => an_object(
                &[],
                &[
                    printer_optional(),
                    ("start", schema::a_start()),
                    (
                        "count",
                        a_count("How many prints.", 1, MOST_JOBS as usize, JOBS as usize),
                    ),
                ],
            ),

            Self::ListFiles => an_object(
                &[],
                &[
                    printer_optional(),
                    schema::root(),
                    (
                        "containing",
                        a_text("Only paths that hold this text, whatever its case."),
                    ),
                    ("start", schema::a_start()),
                    ("count", a_count("How many files.", 1, MOST_FILES, FILES)),
                ],
            ),

            Self::GetFileDetails => an_object(
                &["file"],
                &[
                    printer_optional(),
                    (
                        "file",
                        a_text("The path as list_files gives it, in `gcodes`."),
                    ),
                ],
            ),

            Self::CheckFile => an_object(
                &["file"],
                &[
                    printer_optional(),
                    (
                        "file",
                        a_text("The path as list_files gives it, in `gcodes`."),
                    ),
                    ("start", schema::a_start()),
                    (
                        "count",
                        a_count("How many findings.", 1, MOST_FINDINGS, FINDINGS),
                    ),
                ],
            ),

            Self::ReadFile => an_object(
                &["file"],
                &[
                    printer_optional(),
                    schema::root(),
                    ("file", a_text("The path as list_files gives it.")),
                    (
                        "from_byte",
                        json!({
                            "type": "integer",
                            "minimum": 0,
                            "default": 0,
                            "description": "Where to begin: 0, or `next_byte` of the piece before."
                        }),
                    ),
                    (
                        "bytes",
                        a_count(
                            "How much to read, in bytes.",
                            256,
                            LARGEST_PIECE_OF_A_FILE,
                            PIECE_OF_A_FILE,
                        ),
                    ),
                ],
            ),

            Self::ListMacros => an_object(
                &[],
                &[
                    printer_optional(),
                    (
                        "containing",
                        a_text("Only macros whose name or description holds this text."),
                    ),
                    ("start", schema::a_start()),
                    ("count", a_count("How many macros.", 1, MOST_MACROS, MACROS)),
                ],
            ),

            Self::ExplainGcode => an_object(
                &["gcode"],
                &[
                    printer_optional(),
                    (
                        "gcode",
                        a_text("One or a few lines, as in a file or macro."),
                    ),
                ],
            ),

            Self::SearchGcodeReference => an_object(
                &["words"],
                &[
                    printer_optional(),
                    (
                        "words",
                        a_text("What the command should do, or part of its name."),
                    ),
                ],
            ),

            Self::PausePrint | Self::ResumePrint | Self::CancelPrint => {
                an_object(&["printer"], &[printer_required()])
            }

            Self::StartPrint => an_object(
                &["printer", "file"],
                &[
                    printer_required(),
                    (
                        "file",
                        a_text("The path as list_files gives it, in `gcodes`."),
                    ),
                ],
            ),

            Self::SetTemperature => an_object(
                &["printer", "heater", "celsius"],
                &[
                    printer_required(),
                    (
                        "heater",
                        a_text(
                            "The `object` of a heater from get_temperatures, such as `extruder`.",
                        ),
                    ),
                    (
                        "celsius",
                        a_number("The target in degrees Celsius. 0 is off."),
                    ),
                ],
            ),

            Self::Preheat => an_object(
                &["printer"],
                &[
                    printer_required(),
                    (
                        "nozzle_celsius",
                        a_number(
                            "The target of the nozzle in degrees Celsius. Left out, it stays.",
                        ),
                    ),
                    (
                        "bed_celsius",
                        a_number("The target of the bed in degrees Celsius. Left out, it stays."),
                    ),
                ],
            ),

            Self::Home => an_object(
                &["printer"],
                &[
                    printer_required(),
                    (
                        "axes",
                        a_choice("Which axes to home.", &["all", "x", "y", "z"], "all"),
                    ),
                ],
            ),

            Self::RunMacro => an_object(
                &["printer", "name"],
                &[
                    printer_required(),
                    ("name", a_text("The macro's name from list_macros.")),
                    (
                        "parameters",
                        json!({
                            "type": "object",
                            "description": "Values by the parameter names list_macros gives. Left out, a parameter has its default.",
                            "additionalProperties": {"type": ["string", "number"]}
                        }),
                    ),
                ],
            ),

            Self::WriteFile => an_object(
                &["printer", "root", "path", "text"],
                &[
                    printer_required(),
                    schema::root_required(),
                    (
                        "path",
                        a_text(
                            "A path that does not exist yet, ending in .gcode in `gcodes` and in .cfg in `config`.",
                        ),
                    ),
                    (
                        "text",
                        a_text("The whole text of the file, at most 32 KiB."),
                    ),
                ],
            ),

            Self::RunGcode => an_object(
                &["printer", "gcode"],
                &[
                    printer_required(),
                    ("gcode", a_text("The lines, at most 4000 characters.")),
                ],
            ),

            Self::EmergencyStop => an_object(&[], &[printer_to_stop()]),
        }
    }

    pub fn definition(self) -> Value {
        let reads = self.kind() == Kind::Reading;
        let destroys = matches!(
            self,
            Self::CancelPrint
                | Self::StartPrint
                | Self::RunMacro
                | Self::RunGcode
                | Self::EmergencyStop
        );
        let is_the_same_twice = reads
            || matches!(
                self,
                Self::SetTemperature | Self::Preheat | Self::Home | Self::EmergencyStop
            );

        json!({
            "name": self.name(),
            "title": self.title(),
            "description": self.description(),
            "inputSchema": self.schema(),
            "annotations": {
                "title": self.title(),
                "readOnlyHint": reads,
                "destructiveHint": destroys,
                "idempotentHint": is_the_same_twice,
                "openWorldHint": false
            }
        })
    }

    #[allow(clippy::too_many_lines)]
    pub fn request(self, arguments: Value) -> Result<Request, String> {
        let look = |printer, at| Request::Look { printer, at };
        let act = |printer, deed| Request::Act { printer, deed };
        let counted =
            |count: Option<usize>, usual: usize, most| count.unwrap_or(usual).clamp(1, most);

        Ok(match self {
            Self::ListPrinters => {
                let Nothing {} = read(arguments)?;

                Request::ListPrinters
            }

            Self::GetPrinterState => look(read::<OfAPrinter>(arguments)?.printer, Look::State),
            Self::GetPrintTotals => look(read::<OfAPrinter>(arguments)?.printer, Look::Totals),
            Self::GetBedMesh => look(read::<OfAPrinter>(arguments)?.printer, Look::Mesh),

            Self::GetTemperatures => {
                let TemperaturesOf { printer, minutes } = read(arguments)?;
                let minutes = counted(minutes, MINUTES, MOST_MINUTES);

                look(printer, Look::Temperatures { minutes })
            }

            Self::ReadConsole => {
                let ConsoleOf {
                    printer,
                    count,
                    before,
                } = read(arguments)?;
                let count = counted(count, CONSOLE_LINES, MOST_CONSOLE_LINES);

                look(printer, Look::Console { count, before })
            }

            Self::GetPrintHistory => {
                let HistoryOf {
                    printer,
                    start,
                    count,
                } = read(arguments)?;

                look(
                    printer,
                    Look::History {
                        start: start.unwrap_or_default(),
                        count: count.unwrap_or(JOBS).clamp(1, MOST_JOBS),
                    },
                )
            }

            Self::ListFiles => {
                let FilesOf {
                    printer,
                    root,
                    containing,
                    start,
                    count,
                } = read(arguments)?;

                look(
                    printer,
                    Look::Files {
                        root,
                        containing,
                        start,
                        count: counted(count, FILES, MOST_FILES),
                    },
                )
            }

            Self::GetFileDetails => {
                let DetailsOf { printer, file } = read(arguments)?;

                look(printer, Look::Details { file })
            }

            Self::CheckFile => {
                let CheckOf {
                    printer,
                    file,
                    start,
                    count,
                } = read(arguments)?;

                look(
                    printer,
                    Look::Check {
                        file,
                        start,
                        count: counted(count, FINDINGS, MOST_FINDINGS),
                    },
                )
            }

            Self::ReadFile => {
                let FileOf {
                    printer,
                    root,
                    file,
                    from_byte,
                    bytes,
                } = read(arguments)?;

                look(
                    printer,
                    Look::File {
                        root,
                        file,
                        from_byte,
                        bytes: counted(bytes, PIECE_OF_A_FILE, LARGEST_PIECE_OF_A_FILE).max(256),
                    },
                )
            }

            Self::ListMacros => {
                let MacrosOf {
                    printer,
                    containing,
                    start,
                    count,
                } = read(arguments)?;

                look(
                    printer,
                    Look::Macros {
                        containing,
                        start,
                        count: counted(count, MACROS, MOST_MACROS),
                    },
                )
            }

            Self::ExplainGcode => {
                let Written { printer, gcode } = read(arguments)?;

                look(printer, Look::Explain(short(gcode)?))
            }

            Self::SearchGcodeReference => {
                let Searched { printer, words } = read(arguments)?;

                look(printer, Look::Search(short(words)?))
            }

            Self::PausePrint => act(read::<ToAPrinter>(arguments)?.printer, Deed::Pause),
            Self::ResumePrint => act(read::<ToAPrinter>(arguments)?.printer, Deed::Resume),
            Self::CancelPrint => act(read::<ToAPrinter>(arguments)?.printer, Deed::Cancel),

            Self::StartPrint => {
                let StartOn { printer, file } = read(arguments)?;

                act(printer, Deed::Start { file })
            }

            Self::SetTemperature => {
                let HeatOn {
                    printer,
                    heater,
                    celsius,
                } = read(arguments)?;

                act(printer, Deed::SetTemperature { heater, celsius })
            }

            Self::Preheat => {
                let PreheatOn {
                    printer,
                    nozzle_celsius,
                    bed_celsius,
                } = read(arguments)?;

                if nozzle_celsius.is_none() && bed_celsius.is_none() {
                    return Err("give nozzle_celsius, bed_celsius or both".to_owned());
                }

                act(
                    printer,
                    Deed::Preheat {
                        nozzle: nozzle_celsius,
                        bed: bed_celsius,
                    },
                )
            }

            Self::Home => {
                let HomeOn { printer, axes } = read(arguments)?;

                act(printer, Deed::Home { axes })
            }

            Self::RunMacro => {
                let MacroOn {
                    printer,
                    name,
                    parameters,
                } = read(arguments)?;
                let parameters = parameters
                    .into_iter()
                    .map(|(key, value)| match value {
                        Value::String(text) => Ok((key, text)),
                        Value::Number(number) => Ok((key, number.to_string())),
                        _ => Err(format!("the parameter {key} has to be text or a number")),
                    })
                    .collect::<Result<_, _>>()?;

                act(printer, Deed::RunMacro { name, parameters })
            }

            Self::WriteFile => {
                let WriteOn {
                    printer,
                    root,
                    path,
                    text,
                } = read(arguments)?;

                act(printer, Deed::WriteFile { root, path, text })
            }

            Self::RunGcode => {
                let GcodeOn { printer, gcode } = read(arguments)?;

                act(printer, Deed::RunGcode { text: gcode })
            }

            Self::EmergencyStop => Request::Stop {
                printer: read::<StopWhateverElseIsSaid>(arguments)?
                    .printer
                    .map(|printer| match printer {
                        Value::String(name) => name,
                        no_name => no_name.to_string(),
                    }),
            },
        })
    }
}

fn read<T: DeserializeOwned>(arguments: Value) -> Result<T, String> {
    let arguments = if arguments.is_null() {
        json!({})
    } else {
        arguments
    };

    serde_json::from_value(arguments).map_err(|problem| problem.to_string())
}

fn short(text: String) -> Result<String, String> {
    if text.chars().count() > LONGEST_EXPLAINED {
        Err(format!("at most {LONGEST_EXPLAINED} characters at a time"))
    } else {
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(schema: &Value) -> Value {
        match schema["type"].as_str() {
            Some("number" | "integer") => schema["minimum"].as_u64().map_or(json!(60), Value::from),
            Some("object") => json!({}),
            _ => schema["enum"][0]
                .as_str()
                .map_or(json!("benchy.gcode"), Value::from),
        }
    }

    #[test]
    fn every_tool_takes_what_its_schema_describes_and_nothing_else() {
        for tool in Tool::ALL {
            let definition = tool.definition();
            let schema = &definition["inputSchema"];
            let mut arguments: Map<String, Value> = schema["properties"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(name, schema)| (name.clone(), example(schema)))
                .collect();
            let required = schema["required"].as_array().cloned().unwrap_or_default();

            let least: Map<String, Value> = required
                .iter()
                .map(|name| name.as_str().unwrap().to_owned())
                .map(|name| (name.clone(), arguments[&name].clone()))
                .collect();
            let name = tool.name();

            assert!(tool.request(arguments.clone().into()).is_ok(), "{name}");
            assert!(
                *tool == Tool::Preheat || tool.request(least.into()).is_ok(),
                "{name}"
            );
            assert_eq!(schema["additionalProperties"], false, "{name}");

            for missing in required {
                let mut arguments = arguments.clone();

                arguments.remove(missing.as_str().unwrap());

                assert!(tool.request(arguments.into()).is_err(), "{name} {missing}");
            }

            arguments.insert("level".to_owned(), json!("asking"));

            assert_eq!(
                tool.request(arguments.into()).is_ok(),
                *tool == Tool::EmergencyStop,
                "{name}"
            );
        }
    }

    #[test]
    fn a_stop_is_understood_whatever_else_is_said_with_it() {
        let asked = Tool::EmergencyStop.request(json!({"printer": "Bench", "reason": "smoke"}));

        assert!(matches!(asked, Ok(Request::Stop { printer: Some(name) }) if name == "Bench"));
    }

    #[test]
    fn only_what_reads_is_called_reading() {
        for tool in Tool::ALL {
            let annotations = &tool.definition()["annotations"];

            assert_eq!(annotations["readOnlyHint"], tool.kind() == Kind::Reading);
            assert!(
                annotations["readOnlyHint"] == false || annotations["destructiveHint"] == false
            );
        }
    }

    #[test]
    fn every_tool_that_asks_says_so() {
        for tool in Tool::ALL {
            let says_so = tool
                .description()
                .contains("the person in tiller's window first")
                || tool.description().contains("Asks in tiller's window first");

            assert_eq!(says_so, tool.kind() == Kind::Asking, "{}", tool.name());
        }
    }

    #[test]
    fn nothing_that_is_never_offered_has_a_tool() {
        for word in [
            "restart", "reboot", "shutdown", "power", "user", "login", "key", "password", "access",
            "account", "update", "delete", "limit", "save", "allow",
        ] {
            assert!(
                Tool::ALL.iter().all(|tool| !tool.name().contains(word)),
                "{word}"
            );
        }
    }
}
