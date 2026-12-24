use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

use gpiocdev::{
    Chip, Error, Request,
    line::{Direction, Value},
};
use parking_lot::Mutex;

use super::OutputLine;

const WHO_USES_IT: &str = "tillerd";

type Lines = BTreeMap<(PathBuf, u32), Arc<HeldLine>>;

static HELD_WHILE_THE_PROCESS_LIVES: Mutex<Lines> = Mutex::new(Lines::new());

struct HeldLine(Request);

pub fn output_line(
    chip: &Path,
    line: u32,
    is_high_at_first: bool,
) -> io::Result<Arc<dyn OutputLine>> {
    let mut held = HELD_WHILE_THE_PROCESS_LIVES.lock();
    let name = (chip.to_owned(), line);

    if let Some(line) = held.get(&name) {
        return Ok(line.clone());
    }

    let requested = Arc::new(HeldLine(
        request(chip, line, is_high_at_first).map_err(io::Error::other)?,
    ));

    held.insert(name, requested.clone());

    Ok(requested)
}

fn request(chip: &Path, line: u32, is_high_at_first: bool) -> Result<Request, Error> {
    let direction = Chip::from_path(chip)?.line_info(line)?.direction;

    let request = Request::builder()
        .on_chip(chip)
        .with_consumer(WHO_USES_IT)
        .with_line(line)
        .as_is()
        .request()?;

    let level = if direction == Direction::Output {
        request.value(line)?
    } else {
        level(is_high_at_first)
    };
    let mut config = request.config();

    config.as_output(level);
    request.reconfigure(&config)?;

    Ok(request)
}

fn level(is_high: bool) -> Value {
    if is_high {
        Value::Active
    } else {
        Value::Inactive
    }
}

impl OutputLine for HeldLine {
    fn is_high(&self) -> io::Result<bool> {
        self.0
            .lone_value()
            .map(|value| value == Value::Active)
            .map_err(io::Error::other)
    }

    fn drive(&self, is_high: bool) -> io::Result<()> {
        self.0
            .set_lone_value(level(is_high))
            .map_err(io::Error::other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chip_that_is_not_there_is_an_error_and_nothing_is_held() {
        let folder = tempfile::tempdir().unwrap();
        let chip = folder.path().join("gpiochip0");

        assert!(output_line(&chip, 26, false).is_err());
        assert!(
            !HELD_WHILE_THE_PROCESS_LIVES
                .lock()
                .contains_key(&(chip, 26))
        );
    }
}
