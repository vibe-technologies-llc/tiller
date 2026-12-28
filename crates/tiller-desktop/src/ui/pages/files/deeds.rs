use std::rc::Rc;

use gpui::{App, Entity, Window};
use tiller_client::{Action, DownloadWay, FileDeed, FilePath, OfferedDeed, Session, Subject};

use super::{
    forms::{ask_for_a_new_name, ask_where_to},
    sending::Sending,
};
use crate::{
    connection::{Answer, Outcome},
    desk::Desk,
    ui::{controls::Controls, pages::viewer::ViewerDesk},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Became {
    Gone,
    Renamed(FilePath),
}

pub type OnDone = Rc<dyn Fn(Became, &mut Window, &mut App)>;

#[derive(Clone)]
pub struct Deeds {
    pub controls: Controls,
    pub desk: Entity<Desk>,
    pub sending: Entity<Sending>,
    pub viewer: ViewerDesk,
    pub shows_hidden: bool,
}

impl Deeds {
    pub fn offered_with_one(session: &Session, path: &FilePath) -> Vec<OfferedDeed> {
        FileDeed::with_one(session, path)
    }

    pub fn does(
        &self,
        deed: FileDeed,
        paths: Vec<FilePath>,
        on_done: OnDone,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(first) = paths.first().cloned() else {
            return;
        };

        match deed {
            FileDeed::Rename => ask_for_a_new_name(&self.controls, first, on_done, window, cx),
            FileDeed::Move => ask_where_to(self, paths, on_done, window, cx),

            FileDeed::Download => {
                let way = self
                    .controls
                    .connection
                    .read(cx)
                    .read(|session| FileDeed::download_way(session, &paths));

                match way {
                    Some(DownloadWay::Direct(path)) => {
                        self.sending.update(cx, |_, cx| Sending::fetch(path, cx));
                    }

                    Some(DownloadWay::Pack(call)) => {
                        self.sending
                            .update(cx, |sending, cx| sending.pack(&call, cx));
                    }

                    None => {}
                }
            }

            FileDeed::View => self.viewer.view(first, cx),
            FileDeed::Select => {}

            FileDeed::Edit => {
                if let Some(subject) = Subject::of_a_file(&first) {
                    self.desk.update(cx, |desk, cx| desk.edit(subject, cx));
                }
            }

            FileDeed::Print | FileDeed::Enqueue | FileDeed::Delete => {
                let action = self
                    .controls
                    .connection
                    .read(cx)
                    .read(|session| deed.action(session, &paths));

                if let Some(action) = action {
                    let on_answer = move |outcome, window: &mut Window, cx: &mut App| {
                        if outcome == Outcome::Done && deed == FileDeed::Delete {
                            on_done(Became::Gone, window, cx);
                        }
                    };

                    press(&self.controls, &action, on_answer, window, cx);
                }
            }
        }
    }
}

pub fn press(
    controls: &Controls,
    action: &Action,
    on_answer: impl FnOnce(Outcome, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let (told, sent) = async_channel::bounded::<Answer>(1);

    window
        .spawn(cx, async move |cx| {
            let Ok(answer) = sent.recv().await else {
                return;
            };
            let Ok(outcome) = answer.recv().await else {
                return;
            };

            let _the_window_may_be_gone = cx.update(|window, cx| on_answer(outcome, window, cx));
        })
        .detach();
    controls.press(
        action,
        move |answer, _| {
            let _sent_only_once = told.try_send(answer);
        },
        window,
        cx,
    );
}
