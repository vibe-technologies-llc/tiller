use tiller_protocol::calls::checks::{TriedMacro, TryMacroOut};

use crate::{ApiError, Context, apart, checks::PrinterAsTold, turns::Urgency};

pub async fn try_out(context: Context, asked: TryMacroOut) -> Result<TriedMacro, ApiError> {
    let app = &context.app;
    let longest = app.limits().macro_bytes;

    if asked.gcode.len() + asked.name.len() > longest {
        return Err(ApiError::MacroTooLong(longest));
    }

    let _turn = app
        .checks()
        .macros
        .take(Urgency::SomeoneWaits)
        .await
        .ok_or(ApiError::TooManyCalls)?;

    let known = app.checks().printer();
    let nothing = PrinterAsTold::nothing();
    let printer = known.as_ref().map_or(&nothing, |known| &*known.told);
    let tests = app.checks().tests();

    apart::try_macro(app, printer, &tests, asked.name, asked.gcode)
        .await
        .map_err(ApiError::MacroNotTriedOut)
}
