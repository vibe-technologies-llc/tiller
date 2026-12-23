use crate::{
    Action, Dial, Fan, Pin, Printer, Scale, Session, format, shared_reason,
    tell_apart::{Named, tell_apart},
};

const PERCENT: f64 = 100.0;
const ON: &str = "on";

#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub object: String,
    pub name: String,
    pub knob: Knob,
    kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Knob {
    Dialled { scale: Scale, unit: &'static str },
    Switched,
    KlippersOwn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Fan,
    Pin,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShownOutput {
    pub value: f64,
    pub words: String,
    pub turns: Option<String>,
    pub is_old: bool,
}

impl Output {
    pub fn all(session: &Session) -> Vec<Self> {
        let printer = session.known().printer;

        let mut all: Vec<_> = printer
            .fans()
            .iter()
            .map(Self::from)
            .chain(printer.pins().iter().map(Self::from))
            .collect();

        tell_apart(&mut all);
        all
    }

    pub fn title(all: &[Self]) -> &'static str {
        let has = |kind| all.iter().any(|output| output.kind == kind);

        match (has(Kind::Fan), has(Kind::Pin)) {
            (true, false) => "Fans",
            (false, true) => "Outputs",
            _ => "Fans and outputs",
        }
    }

    pub fn shared_refusal(session: &Session) -> Option<String> {
        shared_reason(
            Self::all(session)
                .iter()
                .filter(|output| output.knob != Knob::KlippersOwn)
                .map(|output| output.refusal(session)),
        )
    }

    pub fn set_to(&self, value: f64) -> Action {
        let object = self.object.clone();

        match self.kind {
            Kind::Fan => Action::SetFan {
                object,
                speed: value / PERCENT,
            },

            Kind::Pin => Action::SetPin { object, value },
        }
    }

    pub fn turned(&self, is_on: bool) -> Action {
        self.set_to(f64::from(u8::from(is_on)))
    }

    pub fn refusal(&self, session: &Session) -> Option<String> {
        session
            .offer(&self.turned(false))
            .reason()
            .map(ToString::to_string)
    }
}

impl From<&Fan> for Output {
    fn from(fan: &Fan) -> Self {
        Self {
            object: fan.object.clone(),
            name: fan.name.clone(),
            knob: if fan.is_settable() {
                fan.dial().into()
            } else {
                Knob::KlippersOwn
            },
            kind: Kind::Fan,
        }
    }
}

impl From<&Pin> for Output {
    fn from(pin: &Pin) -> Self {
        let knob = match pin.dial() {
            _ if !pin.is_settable => Knob::KlippersOwn,
            Some(dial) => dial.into(),
            None => Knob::Switched,
        };

        Self {
            object: pin.object.clone(),
            name: pin.name.clone(),
            knob,
            kind: Kind::Pin,
        }
    }
}

impl From<Dial> for Knob {
    fn from(Dial { scale, unit, .. }: Dial) -> Self {
        Self::Dialled { scale, unit }
    }
}

impl Named for Output {
    fn object(&self) -> &str {
        &self.object
    }

    fn name(&mut self) -> &mut String {
        &mut self.name
    }
}

impl ShownOutput {
    pub fn of(session: &Session, object: &str) -> Self {
        let known = session.known();
        let is_old = known.old_since.is_some();

        Self {
            is_old,
            ..Self::fan(known.printer, object)
                .or_else(|| Self::pin(known.printer, object))
                .unwrap_or_default()
        }
    }

    pub fn is_on(&self) -> bool {
        self.value > 0.0
    }

    fn fan(printer: &Printer, object: &str) -> Option<Self> {
        let fan = printer.fan(object)?;

        Some(Self {
            value: fan.dial().value,
            words: format::percentage(fan.speed),
            turns: fan.turns(),
            is_old: false,
        })
    }

    fn pin(printer: &Printer, object: &str) -> Option<Self> {
        let pin = printer.pin(object)?;
        let on_or_off = if pin.is_on() { ON } else { format::OFF };

        Some(Self {
            value: pin.value,
            words: pin
                .dial()
                .map_or_else(|| on_or_off.to_owned(), |dial| dial.scale.show(dial.value)),
            turns: None,
            is_old: false,
        })
    }
}
