mod bar;
mod code;
mod desk;
mod drawn;
mod field;
mod foot;
mod pointer;
mod questions;
mod side;
mod typed;

use leptos::prelude::*;
use tiller_client::{
    Editor, EditorBlank, FoundInstruction, ShownExplanation, ShownMistake, Subject, WayBack,
};

pub use self::desk::EditorDesk;
#[cfg(debug_assertions)]
pub use self::foot::SavingLine;
use self::{
    bar::{FindBar, NameBar, Tools},
    code::Code,
    field::Typing,
    foot::Foot,
    questions::Questions,
    side::{Explained, Hint, LookUp, MistakeList},
};
use crate::{
    browser::{is_held_in_a_hand, since_the_epoch},
    link::Feed,
    parts::{
        button::{Button, IconButton},
        card::Card,
        empty::Empty,
        icon::Icon,
        progress::Progress,
    },
    routes::{Route, Router},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    LookUp,
    Explanation,
    Mistakes,
}

#[derive(Clone, Copy)]
pub struct Paper {
    pub typing: Typing,
    pub panel: RwSignal<Option<Panel>>,
    pub is_finding: RwSignal<bool>,
}

impl Panel {
    fn name(self) -> &'static str {
        match self {
            Self::LookUp => "look-up",
            Self::Explanation => "explanation",
            Self::Mistakes => "mistakes",
        }
    }
}

impl Paper {
    pub fn on(desk: EditorDesk) -> Self {
        let is_finding = RwSignal::new(false);

        Self {
            typing: Typing::new(desk, Callback::new(move |()| is_finding.set(true))),
            panel: RwSignal::new(None),
            is_finding,
        }
    }

    pub fn desk(self) -> EditorDesk {
        self.typing.desk
    }

    pub fn go_back_to_the_text(self) {
        self.panel.set(None);
        self.typing.take_the_focus();
    }

    pub fn turn_over(self, panel: Panel) {
        self.panel
            .update(|open| *open = (*open != Some(panel)).then_some(panel));
    }
}

fn address_of(way_back: &WayBack) -> String {
    match way_back {
        WayBack::Page(page) => Route::path_to(*page),
        WayBack::Folder(folder) => Route::path_to_folder(folder),
    }
}

#[component]
pub fn EditorPage(subject: Subject) -> impl IntoView {
    let desk = expect_context::<EditorDesk>();
    let paper = Paper::on(desk);

    let router = expect_context::<Router>();
    let way_back = subject.way_back();

    desk.open(subject);
    on_cleanup(move || desk.close());

    let is_open = desk.follow_the_text(|editor| editor.is_open());
    let title = desk.follow_the_text(|editor| editor.title().to_owned());
    let edited = desk.follow_the_text(|editor| editor.subject().cloned());

    Effect::new(move |_| {
        let address = edited.get().as_ref().and_then(Route::path_to_edit);

        if let Some(address) = address {
            router.is_now_called(&address);
        }
    });

    Effect::new(move |_| {
        if is_open.get() && !is_held_in_a_hand() {
            request_animation_frame(move || paper.typing.take_the_focus());
        }
    });

    view! {
        <div class="editor" data-panel=move || paper.panel.get().map(Panel::name)>
            <header class="editor-head">
                <a class="link back" href=address_of(&way_back)>{way_back.label()}</a>
                <h1>{title}</h1>
            </header>
            <Inside paper />
        </div>
        <Questions paper />
    }
}

#[component]
pub fn Inside(paper: Paper) -> impl IntoView {
    let desk = paper.desk();
    let blank = desk.follow(Feed::Printer, |_, editor| editor.blank(since_the_epoch()));
    let has_text = desk.follow_the_text(|editor| editor.is_open() || !editor.text().is_empty());
    let naming = desk.follow_the_text(|editor| editor.naming().map(|one| one.proposed.clone()));

    view! {
        <Show
            when=move || has_text.get()
            fallback=move || view! { <Blank blank on_again=move |()| try_again(desk) /> }
        >
            <Tools paper />
            <Show when=move || paper.is_finding.get()>
                <FindBar paper />
            </Show>
            {move || naming.get().map(|proposed| view! { <NameBar paper proposed /> })}
            <Show when=move || blank.read().is_some()>
                <Arriving blank />
            </Show>
            <Desktop paper />
            <Foot paper />
        </Show>
    }
}

fn try_again(desk: EditorDesk) {
    desk.change(Editor::try_again);
}

#[component]
fn Desktop(paper: Paper) -> impl IntoView {
    let label = paper
        .desk()
        .follow_the_text(|editor| editor.title().to_owned());
    let close = move || {
        view! {
            <span class="editor-put-away">
                <IconButton
                    label=Editor::PUT_AWAY
                    icon=Icon::Close
                    on_press=move |()| paper.go_back_to_the_text()
                />
            </span>
        }
    };

    view! {
        <div class="editor-desk">
            <div class="editor-text">
                <Code typing=paper.typing label />
                <Hint paper />
            </div>
            <div class="editor-side">
                <div class="editor-card" data-card=Panel::LookUp.name()>
                    <Card title=FoundInstruction::LABEL tools=close>
                        <LookUp paper />
                    </Card>
                </div>
                <div class="editor-card" data-card=Panel::Explanation.name()>
                    <Card title=ShownExplanation::TITLE tools=close>
                        <Explained desk=paper.desk() />
                    </Card>
                </div>
                <div class="editor-card" data-card=Panel::Mistakes.name()>
                    <Card title=ShownMistake::TITLE tools=close>
                        <MistakeList paper />
                    </Card>
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn Blank(
    #[prop(into)] blank: Signal<Option<EditorBlank>>,
    #[prop(into)] on_again: Callback<()>,
) -> impl IntoView {
    let title = Memo::new(move |_| {
        blank
            .read()
            .as_ref()
            .map_or_default(|one| one.title.clone())
    });
    let words = Memo::new(move |_| {
        blank
            .read()
            .as_ref()
            .map_or_default(|one| one.words.clone())
    });
    let can_be_tried_again = Memo::new(move |_| {
        blank
            .read()
            .as_ref()
            .is_some_and(|one| one.can_be_tried_again)
    });

    view! {
        <Empty icon=Icon::Code title words>
            <Coming blank />
            <Show when=move || can_be_tried_again.get()>
                <Button label=EditorBlank::TRY_AGAIN on_press=on_again />
            </Show>
        </Empty>
    }
}

#[component]
fn Arriving(#[prop(into)] blank: Signal<Option<EditorBlank>>) -> impl IntoView {
    view! {
        <div class="editor-arriving" role="status">
            <Coming blank />
            <p class="quiet">
                {move || blank.read().as_ref().map_or_default(|one| one.words.clone())}
            </p>
        </div>
    }
}

#[component]
fn Coming(blank: Signal<Option<EditorBlank>>) -> impl IntoView {
    let transfer = Memo::new(move |_| blank.read().as_ref().and_then(|one| one.transfer.clone()));
    let words = Memo::new(move |_| {
        transfer
            .read()
            .as_ref()
            .map_or_default(|one| one.words.clone())
    });
    let title = Memo::new(move |_| {
        blank
            .read()
            .as_ref()
            .map_or_default(|one| one.title.clone())
    });
    let fraction = Memo::new(move |_| {
        transfer
            .read()
            .as_ref()
            .and_then(|one| one.fraction)
            .unwrap_or_default()
    });

    view! {
        <Show when=move || transfer.read().is_some()>
            <div class="editor-coming">
                <p class="figures">{words}</p>
                <Progress label=title fraction shown=words />
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests;
