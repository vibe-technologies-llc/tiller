use std::time::{Duration, Instant};

use gpui::{App, Global, Keystroke, Window};

const LONGER_THAN_ANY_KEY_WAITS_TO_REPEAT: Duration = Duration::from_secs(5);
const BETWEEN_A_FALSE_RELEASE_AND_ITS_REPEAT: Duration = Duration::from_millis(30);

#[derive(Default)]
struct Pressed {
    down: Option<String>,
    just_let_go: Option<(String, Instant)>,
    spent: Option<Spent>,
}

impl Global for Pressed {}

struct Spent {
    key: String,
    heard: Instant,
    let_go: Option<Instant>,
}

impl Spent {
    fn is_still_down(&self, now: Instant) -> bool {
        match self.let_go {
            Some(let_go) => now.duration_since(let_go) < BETWEEN_A_FALSE_RELEASE_AND_ITS_REPEAT,
            None => now.duration_since(self.heard) < LONGER_THAN_ANY_KEY_WAITS_TO_REPEAT,
        }
    }
}

impl Pressed {
    fn goes_down(&mut self, key: &str, is_platform: bool, now: Instant) -> bool {
        if let Some(spent) = &mut self.spent
            && spent.key == key
            && spent.is_still_down(now)
        {
            spent.heard = now;
            spent.let_go = None;
            return true;
        }

        self.spent = None;
        self.just_let_go = None;
        self.down = (!is_platform).then(|| key.to_owned());
        false
    }

    fn goes_up(&mut self, key: &str, now: Instant) {
        if let Some(down) = self.down.take_if(|down| down == key)
            && matches!(down.as_str(), "enter" | "space")
        {
            self.just_let_go = Some((down, now));
        }

        if let Some(spent) = self.spent.as_mut().filter(|spent| spent.key == key) {
            spent.let_go = Some(now);
        }
    }

    fn spend(&mut self, now: Instant) {
        if let Some(key) = self.down.clone() {
            self.spent = Some(Spent {
                key,
                heard: now,
                let_go: None,
            });
        } else if let Some((key, let_go)) = self.just_let_go.as_ref()
            && now.duration_since(*let_go) < BETWEEN_A_FALSE_RELEASE_AND_ITS_REPEAT
        {
            self.spent = Some(Spent {
                key: key.clone(),
                heard: now,
                let_go: Some(*let_go),
            });
        }
    }

    fn is_spent(&self, key: &str) -> bool {
        self.spent.as_ref().is_some_and(|spent| spent.key == key)
    }

    fn forget(&mut self) {
        *self = Self::default();
    }
}

pub fn goes_down(keystroke: &Keystroke, cx: &mut App) -> bool {
    let now = cx.background_executor().now();

    cx.default_global::<Pressed>()
        .goes_down(&keystroke.key, keystroke.modifiers.platform, now)
}

pub fn goes_up(keystroke: &Keystroke, cx: &mut App) {
    let now = cx.background_executor().now();

    cx.default_global::<Pressed>().goes_up(&keystroke.key, now);
}

pub fn spend_the_key_down(window: &Window, cx: &mut App) {
    if !window.last_input_was_keyboard() {
        return;
    }

    let now = cx.background_executor().now();

    cx.default_global::<Pressed>().spend(now);
}

pub fn is_spent(keystroke: &Keystroke, cx: &App) -> bool {
    cx.try_global::<Pressed>()
        .is_some_and(|pressed| pressed.is_spent(&keystroke.key))
}

pub fn forget(cx: &mut App) {
    cx.default_global::<Pressed>().forget();
}
