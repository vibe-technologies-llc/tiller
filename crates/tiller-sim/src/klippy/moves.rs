use super::{
    Klippy,
    jobs::{DONE, Outcome, Wait},
};
use crate::{
    command::Command,
    heater::COLDEST_EXTRUSION,
    position::{EXTRUDER_AXIS, Position},
    refusal::Refusal,
};

const AXIS_WORDS: [&str; 4] = ["X", "Y", "Z", "E"];
const OFFSET_ADJUSTMENTS: [&str; 4] = ["X_ADJUST", "Y_ADJUST", "Z_ADJUST", "E_ADJUST"];

impl Klippy {
    pub(super) fn move_by_words(&mut self, command: &Command) -> Outcome {
        let unparsable = |_| Refusal::UnparsableMove {
            line: command.line().to_owned(),
        };
        let mut words = [None; 4];

        for (word, axis) in words.iter_mut().zip(AXIS_WORDS) {
            *word = command.number(axis).map_err(unparsable)?;
        }

        let target = self.moves.target(words);

        if let Some(feedrate) = command.number("F").map_err(unparsable)? {
            if feedrate <= 0.0 {
                return Err(Refusal::InvalidSpeed {
                    line: command.line().to_owned(),
                });
            }

            self.moves.set_feedrate(feedrate);
        }

        self.go(target, self.moves.now.speed)
    }

    pub(super) fn go(&mut self, target: Position, speed: f64) -> Outcome {
        let last = self.moves.now.last;

        if let Some(real_target) = self.exclusion.redirect(last, target) {
            let can_extrude = self.can_extrude();

            self.toolhead.move_to(real_target, speed, can_extrude)?;
        }

        let extruded = self
            .moves
            .extruded_by_gcode(target[EXTRUDER_AXIS] - last[EXTRUDER_AXIS]);

        self.moves.now.last = target;
        self.stats.note_extrusion(extruded, self.now);

        if self.toolhead.motion.is_moving() {
            self.idle.note_motion(self.now);
        }

        Ok(Some(Wait::Lookahead))
    }

    pub(super) fn probe_move(
        &mut self,
        coordinates: [Option<f64>; 3],
        speed: f64,
    ) -> Result<(), Refusal> {
        let mut target = self.toolhead.commanded();

        for (axis, coordinate) in target.iter_mut().zip(coordinates) {
            *axis = coordinate.unwrap_or(*axis);
        }

        self.toolhead.move_to(target, speed, false)?;
        self.idle.note_motion(self.now);
        self.forget_last_move();

        Ok(())
    }

    pub(super) fn forget_last_move(&mut self) {
        self.moves.now.last = self.exclusion.as_typed(self.toolhead.commanded());
    }

    pub(super) fn can_extrude(&self) -> bool {
        self.extruder.reading() >= COLDEST_EXTRUSION
    }

    pub(super) fn dwell(&mut self, command: &Command) -> Outcome {
        let milliseconds = command.number_from("P", 0.0)?.unwrap_or_default();

        self.toolhead.dwell(milliseconds / 1000.0);
        self.idle.note_motion(self.now);

        DONE
    }

    pub(super) fn set_position(&mut self, command: &Command) -> Outcome {
        let mut words = [None; 4];

        for (word, axis) in words.iter_mut().zip(AXIS_WORDS) {
            *word = command.number(axis)?;
        }

        self.moves.set_position(words);

        DONE
    }

    pub(super) fn override_speed(&mut self, command: &Command) -> Outcome {
        self.moves.override_speed(percentage(command)?);

        DONE
    }

    pub(super) fn override_extrusion(&mut self, command: &Command) -> Outcome {
        self.moves.override_extrusion(percentage(command)?);

        DONE
    }

    pub(super) fn set_offset(&mut self, command: &Command) -> Outcome {
        let mut target = self.moves.now.last;

        for (axis, (word, adjustment)) in AXIS_WORDS.into_iter().zip(OFFSET_ADJUSTMENTS).enumerate()
        {
            let adjusted = command
                .number(adjustment)?
                .map(|adjustment| self.moves.now.origin[axis] + adjustment);

            if let Some(offset) = command.number(word)?.or(adjusted) {
                target[axis] += self.moves.shift_origin(axis, offset);
            }
        }

        self.go_if_asked(command, target)
    }

    pub(super) fn restore_state(&mut self, command: &Command) -> Outcome {
        let saved = self
            .moves
            .restore(command.text("NAME").unwrap_or("default"))?;

        self.go_if_asked(command, saved)
    }

    fn go_if_asked(&mut self, command: &Command, target: Position) -> Outcome {
        if command.whole("MOVE")?.unwrap_or_default() == 0 {
            return DONE;
        }

        let speed = command
            .number_above("MOVE_SPEED", 0.0)?
            .unwrap_or(self.moves.now.speed);

        self.go(target, speed)
    }
}

fn percentage(command: &Command) -> Result<f64, Refusal> {
    Ok(command.number_above("S", 0.0)?.unwrap_or(100.0) / 100.0)
}
