use std::collections::HashMap;

pub trait Named {
    fn object(&self) -> &str;

    fn name(&mut self) -> &mut String;
}

pub fn tell_apart<T: Named>(all: &mut [T]) {
    let mut counted: HashMap<String, usize> = HashMap::new();

    for named in all.iter_mut() {
        *counted.entry(named.name().clone()).or_default() += 1;
    }

    for named in all {
        if counted[named.name()] > 1 {
            let object = named.object().to_owned();

            *named.name() = object;
        }
    }
}
