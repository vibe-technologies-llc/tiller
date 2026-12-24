use std::collections::HashMap;

use leptos::{html, prelude::*};
use tiller_client::{
    Depth, FilePath, Notice, Reason, Session, ShownUpload, Ticket, Tone, Upload, UploadId, Uploads,
    with_token,
};
use tiller_protocol::Secret;
use web_sys::HtmlInputElement;

use super::follow_the_news;
use crate::{
    browser::{Parcel, Posting, since_the_epoch},
    link::{Feed, Link},
    parts::{
        button::{Button, IconButton, Look},
        dialog::Dialog,
        icon::Icon,
        progress::Progress,
        toned,
    },
};

#[derive(Clone, Copy)]
pub struct UploadDesk {
    link: Link,
    uploads: RwSignal<Uploads>,
    parcels: StoredValue<HashMap<UploadId, Parcel>, LocalStorage>,
    under_way: StoredValue<Option<(UploadId, Posting)>, LocalStorage>,
    waits_for_a_token: RwSignal<Option<(Upload, Ticket<Secret>)>>,
    chooser: NodeRef<html::Input>,
    into: StoredValue<FilePath>,
}

impl UploadDesk {
    pub fn new(link: Link) -> Self {
        Self {
            link,
            uploads: RwSignal::default(),
            parcels: StoredValue::new_local(HashMap::new()),
            under_way: StoredValue::new_local(None),
            waits_for_a_token: RwSignal::new(None),
            chooser: NodeRef::new(),
            into: StoredValue::default(),
        }
    }

    pub fn goes_on_by_itself(self) -> Self {
        let link = self.link;
        let news = follow_the_news(link);
        let has_answered = link.follow(Feed::Answers, move |_| {
            self.waits_for_a_token.with(|waiting| {
                waiting
                    .as_ref()
                    .is_some_and(|(_, token)| !token.is_waiting())
            })
        });

        Effect::new(move |_| {
            news.get();
            self.uploads.track();
            self.go_on();
        });
        Effect::new(move |_| {
            if has_answered.get() {
                self.enter_once_let_in();
            }
        });

        self
    }

    pub fn uploads(self) -> Uploads {
        self.uploads.get()
    }

    pub fn choose(self, folder: &FilePath) {
        self.into.set_value(folder.clone());

        if let Some(chooser) = self.chooser.get_untracked() {
            chooser.click();
        }
    }

    pub fn take(self, folder: &FilePath, parcels: Vec<Parcel>) {
        let mut uploads = self.uploads.get_untracked();

        for parcel in parcels {
            let id = uploads.add(folder, &parcel.name(), parcel.size());

            self.parcels.update_value(|parcels| {
                parcels.insert(id, parcel);
            });
        }

        self.uploads.set(uploads);
    }

    pub fn refuse_a_folder(self, folder: &FilePath, name: &str) {
        self.uploads.update(|uploads| {
            let id = uploads.add(folder, name, 0);

            uploads.end(id, Err(Uploads::NO_FOLDERS.to_owned()));
        });
    }

    pub fn answer(self, is_agreed: bool) {
        self.uploads.update(|uploads| uploads.answer(is_agreed));
    }

    pub fn call_off(self, id: UploadId) {
        self.under_way
            .update_value(|under_way| drop(under_way.take_if(|(sent, _)| *sent == id)));
        self.waits_for_a_token.update(|waiting| {
            waiting.take_if(|(upload, _)| upload.id == id);
        });
        self.uploads.update(|uploads| uploads.call_off(id));
    }

    pub fn go_on(self) {
        let before = self.uploads.get_untracked();
        let mut uploads = before.clone();

        for folder in self.link.read(|session| uploads.folders_to_read(session)) {
            self.link.look_into_folder(&folder, Depth::Here);
        }

        let next = self.link.read(|session| {
            uploads.check(session);
            uploads.begin_the_next(session, since_the_epoch())
        });

        self.parcels.update_value(|parcels| {
            parcels.retain(|id, _| uploads.get(*id).is_some_and(|upload| !upload.is_over()));
        });

        if uploads != before {
            self.uploads.set(uploads);
        }

        if let Some(upload) = next {
            self.begin(upload);
        }
    }

    fn begin(self, upload: Upload) {
        if !self.link.read(Session::needs_a_token) {
            self.post(&upload, Upload::SENT_TO);
            return;
        }

        match self.link.ask_for_a_token() {
            Some(token) => self.waits_for_a_token.set(Some((upload, token))),
            None => self.end(upload.id, Err(Reason::NotConnected.to_string())),
        }
    }

    pub fn enter_once_let_in(self) {
        let waited = self
            .waits_for_a_token
            .try_update(|waiting| waiting.take_if(|(_, token)| !token.is_waiting()))
            .flatten();
        let Some((upload, token)) = waited else {
            return;
        };

        match token.outcome() {
            Some(Ok(token)) => self.post(&upload, &with_token(Upload::SENT_TO, token)),
            _ => self.end(upload.id, Err(Reason::RefusedByServer.to_string())),
        }
    }

    fn post(self, upload: &Upload, address: &str) {
        let id = upload.id;
        let fields = upload.fields();
        let fields = fields
            .each_ref()
            .map(|(name, value)| (*name, value.as_str()));

        let posting = self.parcels.with_value(|parcels| {
            Posting::send(
                address,
                &fields,
                parcels.get(&id)?,
                move |sent| {
                    self.uploads.update(|uploads| uploads.has_sent(id, sent));
                },
                move |answer| self.end(id, answer.outcome()),
            )
        });

        match posting {
            Some(posting) => self.under_way.set_value(Some((id, posting))),
            None => self.end(id, Err(Uploads::LOST.to_owned())),
        }
    }

    fn end(self, id: UploadId, outcome: Result<(), String>) {
        self.under_way
            .update_value(|under_way| drop(under_way.take_if(|(sent, _)| *sent == id)));

        if let (Err(words), Some(upload)) = (&outcome, self.uploads.read_untracked().get(id)) {
            self.link.tell(Notice {
                title: format!("{} was not uploaded", upload.name),
                words: words.clone(),
            });
        }

        self.uploads.update(|uploads| uploads.end(id, outcome));
    }
}

#[component]
pub fn UploadChooser() -> impl IntoView {
    let desk = expect_context::<UploadDesk>();

    let take = move |event| {
        let input: HtmlInputElement = event_target(&event);
        let chosen = input.files().map_or_else(Vec::new, |files| {
            (0..files.length())
                .filter_map(|index| files.item(index))
                .map(Parcel::from)
                .collect()
        });

        desk.take(&desk.into.get_value(), chosen);
        input.set_value("");
    };

    view! {
        <input
            type="file"
            multiple
            hidden
            aria-hidden="true"
            tabindex="-1"
            node_ref=desk.chooser
            on:change=take
        />
    }
}

#[component]
pub fn SendingPanel() -> impl IntoView {
    let desk = expect_context::<UploadDesk>();
    let list = Memo::new(move |_| desk.uploads().shown(since_the_epoch()));
    let words = Memo::new(move |_| desk.uploads().words());
    let is_busy = Memo::new(move |_| desk.uploads().is_busy());

    view! {
        <Show when=move || !list.read().is_empty()>
            <section class="sending" aria-label="Uploads">
                <div class="sending-head">
                    <p role="status">{words}</p>
                    <Show when=move || !is_busy.get()>
                        <IconButton
                            label="Put away"
                            icon=Icon::Close
                            on_press=move |()| desk.uploads.update(Uploads::put_away)
                        />
                    </Show>
                </div>
                <SendingList list on_call_off=move |id| desk.call_off(id) />
            </section>
        </Show>
        <UploadChooser />
        <WouldReplace />
    }
}

#[component]
pub fn SendingList(
    #[prop(into)] list: Signal<Vec<ShownUpload>>,
    #[prop(into)] on_call_off: Callback<UploadId>,
) -> impl IntoView {
    let ids = Memo::new(move |_| {
        list.read()
            .iter()
            .map(|upload| upload.id)
            .collect::<Vec<_>>()
    });

    view! {
        <ul class="sending-list">
            <For each=move || ids.get() key=|id| *id let(id)>
                <SendingLine
                    upload=Memo::new(move |_| {
                        list.read().iter().find(|upload| upload.id == id).cloned()
                    })
                    on_call_off
                />
            </For>
        </ul>
    }
}

#[component]
fn SendingLine(
    upload: Memo<Option<ShownUpload>>,
    on_call_off: Callback<UploadId>,
) -> impl IntoView {
    let name = Memo::new(move |_| {
        upload
            .read()
            .as_ref()
            .map_or_default(|one| one.transfer.name.clone())
    });
    let words = Memo::new(move |_| {
        upload
            .read()
            .as_ref()
            .map_or_default(|one| one.transfer.words.clone())
    });
    let tone = Memo::new(move |_| {
        upload
            .read()
            .as_ref()
            .map_or(Tone::Quiet, |one| one.transfer.tone)
    });
    let fraction = Memo::new(move |_| upload.read().as_ref().and_then(|one| one.transfer.fraction));
    let can_be_called_off = Memo::new(move |_| {
        upload
            .read()
            .as_ref()
            .is_some_and(|one| one.transfer.can_be_called_off)
    });

    let call_off = move |()| {
        if let Some(id) = upload.read_untracked().as_ref().map(|one| one.id) {
            on_call_off.run(id);
        }
    };

    view! {
        <li class="sending-line">
            <span class="sending-name">{name}</span>
            <span class="sending-words state" data-tone=move || toned(tone.get())>
                {words}
            </span>
            <Show when=move || can_be_called_off.get()>
                <IconButton
                    label=Signal::derive(move || format!("Call off {}", name.get()))
                    icon=Icon::Close
                    on_press=call_off
                />
            </Show>
            <Show when=move || fraction.read().is_some()>
                <Progress
                    label=name
                    fraction=Signal::derive(move || fraction.get().unwrap_or_default())
                    shown=words
                />
            </Show>
        </li>
    }
}

#[component]
fn WouldReplace() -> impl IntoView {
    let desk = expect_context::<UploadDesk>();
    let question = Memo::new(move |_| desk.uploads.read().question());

    move || {
        question.get().map(|question| {
            let (consequence, yes, no) = (question.consequence, question.yes, question.no);

            view! {
                <Dialog title=question.title on_close=move |()| desk.answer(false)>
                    <p>{consequence.clone()}</p>
                    <div class="dialog-buttons">
                        <Button
                            label=no.clone()
                            is_first=true
                            on_press=move |()| desk.answer(false)
                        />
                        <Button
                            label=yes.clone()
                            look=Look::Danger
                            on_press=move |()| desk.answer(true)
                        />
                    </div>
                </Dialog>
            }
        })
    }
}
