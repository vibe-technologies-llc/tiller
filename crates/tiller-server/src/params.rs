use std::fmt::{self, Display, Formatter};

use serde::{
    Deserialize, Deserializer,
    de::{
        DeserializeOwned, Error, IntoDeserializer, Visitor,
        value::{MapDeserializer, SeqDeserializer},
    },
    forward_to_deserialize_any,
};
use serde_json::{Map, Value};

#[derive(Deserialize)]
pub struct NoParams {}

#[derive(Debug, thiserror::Error)]
pub enum ParamsError {
    #[error("No data for argument: {0}")]
    Missing(&'static str),
    #[error("Unable to convert argument [{argument}] to {wanted}: value received: {}", in_words(.received))]
    Unconvertible {
        argument: String,
        wanted: Wanted,
        received: Value,
    },
    #[error(
        "Invalid value received for argument '{argument}'.  Expected List type, received {}",
        in_words(.received)
    )]
    NotAList { argument: String, received: Value },
    #[error(transparent)]
    Refused(#[from] serde_json::Error),
}

impl Error for ParamsError {
    fn custom<T: Display>(reason: T) -> Self {
        Self::Refused(serde_json::Error::custom(reason))
    }

    fn missing_field(argument: &'static str) -> Self {
        Self::Missing(argument)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    Bool,
    Float,
    Int,
    Text,
}

impl Display for Wanted {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Bool => "<class 'bool'>",
            Self::Float => "<class 'float'>",
            Self::Int => "<class 'int'>",
            Self::Text => "<class 'str'>",
        })
    }
}

pub fn read<P: DeserializeOwned>(params: Map<String, Value>) -> Result<P, ParamsError> {
    P::deserialize(Argument {
        name: None,
        value: Value::Object(params),
    })
}

struct Argument {
    name: Option<String>,
    value: Value,
}

impl Argument {
    fn inside(name: Option<&String>, value: Value) -> Self {
        Self {
            name: name.cloned(),
            value,
        }
    }

    fn unconvertible(self, wanted: Wanted) -> ParamsError {
        ParamsError::Unconvertible {
            argument: self.name.unwrap_or_default(),
            wanted,
            received: self.value,
        }
    }

    fn visit_int<'de, V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, ParamsError> {
        let whole = match &self.value {
            Value::Number(number) if number.is_f64() => number.as_f64().and_then(truncated),
            Value::Number(number) => whole(&number.to_string()),
            Value::String(text) => whole(text.trim()),
            Value::Bool(flag) => Some(Whole::Signed(i64::from(*flag))),
            _ => None,
        };

        match whole {
            Some(Whole::Signed(number)) => visitor.visit_i64(number),
            Some(Whole::Unsigned(number)) => visitor.visit_u64(number),
            None => Err(self.unconvertible(Wanted::Int)),
        }
    }

    fn visit_float<'de, V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, ParamsError> {
        let float = match &self.value {
            Value::Number(number) => number.as_f64(),
            Value::String(text) => text.trim().parse().ok(),
            Value::Bool(flag) => Some(f64::from(u8::from(*flag))),
            _ => None,
        };

        match float.filter(|float| float.is_finite()) {
            Some(float) => visitor.visit_f64(float),
            None => Err(self.unconvertible(Wanted::Float)),
        }
    }

    fn visit_text<'de, V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, ParamsError> {
        match self.value {
            Value::String(text) => visitor.visit_string(text),
            Value::Number(number) => visitor.visit_string(number.to_string()),
            Value::Bool(true) => visitor.visit_str("True"),
            Value::Bool(false) => visitor.visit_str("False"),
            _ => Err(self.unconvertible(Wanted::Text)),
        }
    }
}

enum Whole {
    Signed(i64),
    Unsigned(u64),
}

fn whole(text: &str) -> Option<Whole> {
    text.parse()
        .map(Whole::Signed)
        .or_else(|_| text.parse().map(Whole::Unsigned))
        .ok()
}

fn truncated(float: f64) -> Option<Whole> {
    whole(&format!("{:.0}", float.trunc()))
}

fn in_words(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn listed(text: &str) -> Vec<Value> {
    text.split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(Value::from)
        .collect()
}

impl IntoDeserializer<'_, ParamsError> for Argument {
    type Deserializer = Self;

    fn into_deserializer(self) -> Self {
        self
    }
}

macro_rules! as_visited {
    ($visit:ident: $($method:ident)*) => {
        $(
            fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, ParamsError> {
                self.$visit(visitor)
            }
        )*
    };
}

impl<'de> Deserializer<'de> for Argument {
    type Error = ParamsError;

    as_visited! {
        visit_int: deserialize_i8 deserialize_i16 deserialize_i32 deserialize_i64
            deserialize_u8 deserialize_u16 deserialize_u32 deserialize_u64
    }

    as_visited! { visit_float: deserialize_f32 deserialize_f64 }

    as_visited! { visit_text: deserialize_str deserialize_string }

    forward_to_deserialize_any! {
        i128 u128 char bytes byte_buf unit unit_struct identifier
    }

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, ParamsError> {
        Ok(self.value.deserialize_any(visitor)?)
    }

    fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, ParamsError> {
        visitor.visit_unit()
    }

    fn deserialize_bool<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, ParamsError> {
        match &self.value {
            Value::Bool(flag) => visitor.visit_bool(*flag),
            Value::String(text) if text.eq_ignore_ascii_case("true") => visitor.visit_bool(true),
            Value::String(text) if text.eq_ignore_ascii_case("false") => visitor.visit_bool(false),
            _ => Err(self.unconvertible(Wanted::Bool)),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, ParamsError> {
        if self.value.is_null() {
            visitor.visit_none()
        } else {
            visitor.visit_some(self)
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, ParamsError> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, ParamsError> {
        let Self { name, value } = self;

        let items = match value {
            Value::Array(items) => items,
            Value::String(text) => listed(&text),

            received => {
                return Err(ParamsError::NotAList {
                    argument: name.unwrap_or_default(),
                    received,
                });
            }
        };

        visitor.visit_seq(SeqDeserializer::new(
            items
                .into_iter()
                .map(|item| Self::inside(name.as_ref(), item)),
        ))
    }

    fn deserialize_tuple<V: Visitor<'de>>(
        self,
        _len: usize,
        visitor: V,
    ) -> Result<V::Value, ParamsError> {
        self.deserialize_seq(visitor)
    }

    fn deserialize_tuple_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _len: usize,
        visitor: V,
    ) -> Result<V::Value, ParamsError> {
        self.deserialize_seq(visitor)
    }

    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, ParamsError> {
        let Self { name, value } = self;

        match value {
            Value::Object(fields) => visitor.visit_map(MapDeserializer::new(
                fields.into_iter().map(|(field, value)| {
                    let argument = Self::inside(name.as_ref().or(Some(&field)), value);

                    (field, argument)
                }),
            )),

            other => Ok(other.deserialize_any(visitor)?),
        }
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, ParamsError> {
        self.deserialize_map(visitor)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, ParamsError> {
        Ok(self.value.deserialize_enum(name, variants, visitor)?)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use super::*;

    #[derive(Debug, PartialEq, Deserialize)]
    struct Wishes {
        count: Option<u32>,
        #[serde(default)]
        offset: i64,
        #[serde(default)]
        since: f64,
        #[serde(default)]
        raw: bool,
        #[serde(default)]
        names: Vec<String>,
        #[serde(default)]
        value: Value,
        #[serde(default)]
        objects: BTreeMap<String, Option<Vec<String>>>,
        title: String,
    }

    fn wish(params: Value) -> Result<Wishes, ParamsError> {
        let Value::Object(params) = params else {
            panic!("arguments are an object");
        };

        read(params)
    }

    #[test]
    fn text_becomes_what_the_handler_asked_for() {
        let wished = wish(json!({
            "count": "5",
            "offset": " -3",
            "since": "12.5",
            "raw": "True",
            "names": "one, two,,three",
            "value": "7",
            "objects": {"toolhead": "position,status", "webhooks": null},
            "title": 12
        }))
        .unwrap();

        assert_eq!(
            wished,
            Wishes {
                count: Some(5),
                offset: -3,
                since: 12.5,
                raw: true,
                names: vec!["one".to_owned(), "two".to_owned(), "three".to_owned()],
                value: json!("7"),
                objects: BTreeMap::from([
                    (
                        "toolhead".to_owned(),
                        Some(vec!["position".to_owned(), "status".to_owned()])
                    ),
                    ("webhooks".to_owned(), None)
                ]),
                title: "12".to_owned(),
            }
        );
    }

    #[test]
    fn json_types_pass_as_they_are() {
        let wished = wish(json!({
            "count": 5.0,
            "offset": -3,
            "since": 12,
            "raw": false,
            "names": ["one"],
            "value": {"foo": [21.5]},
            "title": "t",
            "unknown": {"ignored": true}
        }))
        .unwrap();

        assert_eq!(wished.count, Some(5));
        assert_eq!(wished.offset, -3);
        assert!((wished.since - 12.0).abs() < f64::EPSILON);
        assert_eq!(wished.names, ["one"]);
        assert_eq!(wished.value, json!({"foo": [21.5]}));
    }

    #[test]
    fn what_cannot_be_converted_is_refused_in_moonrakers_words() {
        let refused = |params| wish(params).unwrap_err().to_string();

        assert_eq!(refused(json!({})), "No data for argument: title");
        assert_eq!(
            refused(json!({"count": "5.5"})),
            "Unable to convert argument [count] to <class 'int'>: value received: 5.5"
        );
        assert_eq!(
            refused(json!({"raw": 1})),
            "Unable to convert argument [raw] to <class 'bool'>: value received: 1"
        );
        assert_eq!(
            refused(json!({"since": "nan"})),
            "Unable to convert argument [since] to <class 'float'>: value received: nan"
        );
        assert_eq!(
            refused(json!({"names": 3})),
            "Invalid value received for argument 'names'.  Expected List type, received 3"
        );
        assert!(refused(json!({"count": -1})).contains("-1"));
    }
}
