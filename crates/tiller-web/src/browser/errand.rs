use leptos::task::spawn_local;

pub fn begin(errand: impl Future<Output = ()> + 'static) {
    spawn_local(errand);
}
