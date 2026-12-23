use std::rc::Rc;

use gpui::{Global, TestAppContext};
use tempfile::TempDir;

#[derive(Default)]
struct UntilTheAppIsGone(Vec<Rc<TempDir>>);

impl Global for UntilTheAppIsGone {}

pub fn that_outlives_the_app(cx: &mut TestAppContext) -> Rc<TempDir> {
    let folder = Rc::new(tempfile::tempdir().unwrap());

    cx.update(|cx| {
        cx.default_global::<UntilTheAppIsGone>()
            .0
            .push(Rc::clone(&folder));
    });
    folder
}
