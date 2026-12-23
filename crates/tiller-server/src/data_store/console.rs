use std::{
    collections::VecDeque,
    time::{SystemTime, UNIX_EPOCH},
};

use tiller_protocol::calls::server::{GcodeOrigin, StoredGcode};

#[derive(Debug)]
pub struct Console {
    capacity: usize,
    longest_line: usize,
    lines: VecDeque<StoredGcode>,
}

impl Console {
    pub fn new(capacity: usize, longest_line: usize) -> Self {
        Self {
            capacity,
            longest_line,
            lines: VecDeque::new(),
        }
    }

    pub fn command(&mut self, script: &str, at: SystemTime) {
        if !script.trim().is_empty() {
            self.keep(GcodeOrigin::Command, script, at);
        }
    }

    pub fn response(&mut self, line: &str, at: SystemTime) {
        self.keep(GcodeOrigin::Response, line, at);
    }

    pub fn newest(&self, count: Option<usize>) -> Vec<StoredGcode> {
        let wanted = count.filter(|&count| count > 0).unwrap_or(usize::MAX);
        let older = self.lines.len().saturating_sub(wanted);

        self.lines.iter().skip(older).cloned().collect()
    }

    fn keep(&mut self, origin: GcodeOrigin, message: &str, at: SystemTime) {
        let end = message.floor_char_boundary(self.longest_line);
        let since_the_epoch = at.duration_since(UNIX_EPOCH).unwrap_or_default();

        self.lines.push_back(StoredGcode {
            message: message[..end].to_owned(),
            time: since_the_epoch.as_secs_f64(),
            origin,
        });

        while self.lines.len() > self.capacity {
            self.lines.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::json;

    use super::*;

    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(seconds)
    }

    fn messages(console: &Console, count: Option<usize>) -> Vec<String> {
        console
            .newest(count)
            .into_iter()
            .map(|line| line.message)
            .collect()
    }

    #[test]
    fn commands_and_responses_are_kept_in_the_order_they_happened() {
        let mut console = Console::new(10, 100);

        console.command("STATUS", at(5));
        console.response("// Klipper state: Ready", at(6));

        assert_eq!(
            serde_json::to_value(console.newest(None)).unwrap(),
            json!([
                {"message": "STATUS", "time": 5.0, "type": "command"},
                {"message": "// Klipper state: Ready", "time": 6.0, "type": "response"}
            ])
        );
    }

    #[test]
    fn the_oldest_line_falls_out_of_a_full_store() {
        let mut console = Console::new(2, 100);

        for script in ["G28", "G1 X1", "G1 X2"] {
            console.command(script, at(0));
        }

        assert_eq!(messages(&console, None), ["G1 X1", "G1 X2"]);
    }

    #[test]
    fn a_count_takes_the_newest_and_nought_takes_everything() {
        let mut console = Console::new(10, 100);

        for script in ["A", "B", "C"] {
            console.command(script, at(0));
        }

        assert_eq!(messages(&console, Some(2)), ["B", "C"]);
        assert_eq!(messages(&console, Some(7)), ["A", "B", "C"]);
        assert_eq!(messages(&console, Some(0)), ["A", "B", "C"]);
    }

    #[test]
    fn a_blank_command_is_left_out_and_a_blank_response_is_not() {
        let mut console = Console::new(10, 100);

        console.command(" \n", at(0));
        console.response("", at(0));

        assert_eq!(messages(&console, None), [""]);
    }

    #[test]
    fn a_long_line_is_cut_between_characters() {
        let mut console = Console::new(10, 4);

        console.response("abcäöü", at(0));

        assert_eq!(messages(&console, None), ["abc"]);
    }

    #[test]
    fn a_store_of_no_lines_keeps_none() {
        let mut console = Console::new(0, 100);

        console.command("G28", at(0));

        assert_eq!(messages(&console, None), Vec::<String>::new());
    }
}
