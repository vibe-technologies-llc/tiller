use serde_json::{Value, json};

pub const LED: &str = "toolhead";
pub const LED_OBJECT: &str = "neopixel toolhead";
pub const CHAIN_COUNT: usize = 3;

pub type Color = [f64; 4];

#[derive(Clone, Debug, Default)]
pub struct Led {
    colors: [Color; CHAIN_COUNT],
}

impl Led {
    pub fn set_all(&mut self, color: Color) {
        self.colors = [color; CHAIN_COUNT];
    }

    pub fn set(&mut self, position: usize, color: Color) {
        if let Some(chip) = position
            .checked_sub(1)
            .and_then(|index| self.colors.get_mut(index))
        {
            *chip = color;
        }
    }

    pub fn status(&self) -> Value {
        json!({"color_data": self.colors})
    }
}
