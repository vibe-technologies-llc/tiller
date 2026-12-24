use serde_json::Value;

pub fn at_path<'a>(answer: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(answer, |value, name| {
        value
            .get(name)
            .or_else(|| value.get(name.parse::<usize>().ok()?))
    })
}
