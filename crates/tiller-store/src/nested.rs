use serde_json::{Map, Value};

#[derive(Debug, PartialEq, Eq)]
pub struct NotAnObject {
    pub depth: usize,
}

pub fn depth(value: &Value) -> usize {
    match value {
        Value::Array(items) => 1 + items.iter().map(depth).max().unwrap_or_default(),
        Value::Object(fields) => 1 + fields.values().map(depth).max().unwrap_or_default(),
        _ => 0,
    }
}

pub fn find(record: Value, below: &[String]) -> Option<Value> {
    below.iter().try_fold(record, |value, part| match value {
        Value::Object(mut fields) => fields.remove(part),
        _ => None,
    })
}

pub fn place(
    record: &mut Map<String, Value>,
    below: &[String],
    value: Value,
) -> Result<(), NotAnObject> {
    let Some((field, parents)) = below.split_last() else {
        return Ok(());
    };

    let mut fields = record;

    for (index, parent) in parents.iter().enumerate() {
        let inside = fields
            .entry(parent.as_str())
            .or_insert_with(|| Value::Object(Map::new()));

        fields = match inside {
            Value::Object(fields) => fields,
            _ => return Err(NotAnObject { depth: index + 1 }),
        };
    }

    fields.insert(field.clone(), value);

    Ok(())
}

pub fn take(record: &mut Value, below: &[String]) -> Option<Value> {
    let (field, parents) = below.split_last()?;

    parents
        .iter()
        .try_fold(record, |value, part| value.get_mut(part))?
        .as_object_mut()?
        .remove(field)
}
