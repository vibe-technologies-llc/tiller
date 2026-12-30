use crate::{error::XtaskError, run::run};

const BUILD: &str = "ios/build.sh";
const BUILT: &str = "dist/tiller.ipa";

pub fn install(ipa: Option<&str>) -> Result<(), XtaskError> {
    let ipa = if let Some(given) = ipa {
        given
    } else {
        run(BUILD, &[])?;
        BUILT
    };

    run("xtool", &["install", ipa])
}
