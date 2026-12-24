use serde_json::Value;
use tiller_gcode::check::{Certainty, Check, Finding, Looked, Rendering, Report, Severity};
use tiller_protocol::calls::checks::{
    FindingCertainty, FindingPlace, FindingSeverity, GcodeFinding, GcodeReport, LookedAt,
    MacroRendering, RenderedLine,
};

const LONGEST_TITLE: usize = 200;
const LONGEST_EXPLANATION: usize = 1000;
const LEFT_OUT: char = '…';

pub fn report(report: &Report) -> GcodeReport {
    GcodeReport {
        findings: report.findings.iter().map(finding).collect(),
        left_out: report.left_out,
        lines: report.lines,
        bytes: report.bytes,
        lines_too_long: report.lines_too_long,
        is_complete: report.is_complete,
        knows_the_printer: report.knows_the_printer,
        looked_at: report.checks.iter().copied().map(looked_at).collect(),
        not_followed: report
            .not_followed
            .iter()
            .map(|name| shortened(name, LONGEST_TITLE))
            .collect(),
        summary: shortened(&report.summary(), LONGEST_EXPLANATION),
    }
}

pub fn rendering(rendering: Rendering) -> MacroRendering {
    match rendering {
        Rendering::NotHere => MacroRendering::NotHere,

        Rendering::Done(lines) => MacroRendering::Done(
            lines
                .into_iter()
                .map(|line| RenderedLine {
                    text: line.text,
                    written_in_line: line.written_in_line,
                })
                .collect(),
        ),

        Rendering::NotUnderstood { line, reason } => MacroRendering::NotUnderstood { line, reason },
        Rendering::Refused { said } => MacroRendering::Refused { said },
        Rendering::Failed { reason } => MacroRendering::Failed { reason },
    }
}

fn finding(finding: &Finding) -> GcodeFinding {
    GcodeFinding {
        check: finding.problem.check().map(name_of),
        severity: match finding.severity() {
            Severity::WorthALook => FindingSeverity::WorthALook,
            Severity::CanHarm => FindingSeverity::CanHarm,
            Severity::EndsThePrint => FindingSeverity::EndsThePrint,
        },
        certainty: match finding.certainty {
            Certainty::Possible => FindingCertainty::Possible,
            Certainty::Certain => FindingCertainty::Certain,
        },
        title: shortened(&finding.problem.title(), LONGEST_TITLE),
        explanation: shortened(&finding.problem.explanation(), LONGEST_EXPLANATION),
        place: finding.first.as_ref().map(|place| FindingPlace {
            line: place.line,
            line_starts_at: place.starts_at,
            from: place.range.start,
            to: place.range.end,
        }),
        count: finding.count,
    }
}

fn looked_at((check, looked): (Check, Looked)) -> LookedAt {
    LookedAt {
        check: name_of(check),
        title: check.title().to_owned(),
        is_checked: looked.is_checked(),
        words: looked.in_words().to_owned(),
    }
}

fn name_of(check: Check) -> String {
    match serde_json::to_value(check) {
        Ok(Value::String(name)) => name,
        _ => check.title().to_owned(),
    }
}

fn shortened(text: &str, longest: usize) -> String {
    match text.char_indices().nth(longest) {
        Some((end, _)) => text[..end].chars().chain([LEFT_OUT]).collect(),
        None => text.to_owned(),
    }
}
