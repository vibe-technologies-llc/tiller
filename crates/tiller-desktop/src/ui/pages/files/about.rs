use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, FontWeight, IntoElement, Render, Subscription,
    Window, div, prelude::*, px,
};
use tiller_client::{
    AboutFile, Depth, FileBlank, FileDeed, FilePath, OfferedDeed, Reach, Session, Topic,
};

use super::{
    super::sections::sections,
    browser::nothing_to_show,
    check::FileCheck,
    deeds::{Became, Deeds},
};
use crate::{
    clock::{seconds_east, since_the_epoch},
    connection::{Feed, Heard, Watch},
    ui::{
        parts::{
            button::{Button, Look},
            picture::Picture,
        },
        pressed::spend_the_key_down,
        skin::Skin,
    },
};

const PICTURE_SIDE: f32 = 240.0;
const PICTURE_PIXELS: u32 = 480;
const PRINTS_LOOKED_THROUGH: usize = 100;
const GAP: f32 = 20.0;
const BARE_PADDING: f32 = 15.0;

type GoOn = Rc<dyn Fn(Option<FilePath>, &mut Window, &mut App)>;
type Told = Result<AboutFile, Option<FileBlank>>;

pub struct About {
    deeds: Deeds,
    path: FilePath,
    told: Told,
    picture: Entity<Picture>,
    check: Entity<FileCheck>,
    offered: Watch<Vec<OfferedDeed>>,
    go_on: GoOn,
    back: FocusHandle,
    _following: Subscription,
}

impl About {
    pub fn new(
        deeds: Deeds,
        path: FilePath,
        go_on: impl Fn(Option<FilePath>, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let connection = deeds.controls.connection.clone();
        let back = cx.focus_handle().tab_stop(true);
        let (shown, asked) = (path.clone(), path.clone());

        let picture = cx.new(|cx| {
            Picture::new(
                connection.clone(),
                move |session| tell(session, &shown).ok()?.picture,
                cx,
            )
        });
        let check = cx.new(|cx| FileCheck::new(&connection, path.clone(), cx));
        let offered = Watch::new(&connection, Feed::Printer, cx, move |session| {
            Deeds::offered_with_one(session, &asked)
        });

        if let Some(folder) = path.parent() {
            connection.read(cx).read_files(&folder, Depth::Here);
        }

        connection
            .read(cx)
            .read_prints(Reach::newest(PRINTS_LOOKED_THROUGH));
        spend_the_key_down(window, cx);
        window.focus(&back, cx);

        let mut about = Self {
            _following: cx.subscribe(&connection, |about, _, Heard(changes), cx| {
                let is_news = [Topic::Files, Topic::Prints]
                    .into_iter()
                    .any(|topic| changes.is_about(topic));

                if is_news || Feed::Printer.is_touched_by(changes) {
                    about.look_again(cx);
                }
            }),
            deeds,
            path,
            told: Err(None),
            picture,
            check,
            offered,
            go_on: Rc::new(go_on),
            back,
        };

        about.look_again(cx);
        about
    }

    pub fn path(&self) -> &FilePath {
        &self.path
    }

    pub fn look_again(&mut self, cx: &mut Context<Self>) {
        let told = self
            .deeds
            .controls
            .connection
            .read(cx)
            .read(|session| tell(session, &self.path));

        if told != self.told {
            self.told = told;
            cx.notify();
        }
    }

    fn head(&self, about: &AboutFile, skin: Skin) -> impl IntoElement + use<> {
        let state = (!about.headline.is_empty()).then(|| {
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_size(px(13.0))
                .text_color(skin.muted)
                .child(div().size(px(8.0)).rounded_full().bg(skin.tone(about.tone)))
                .child(about.headline.clone())
        });
        let picture = about.printing.is_some().then(|| {
            div()
                .flex_none()
                .size(px(PICTURE_SIDE))
                .child(self.picture.clone())
        });

        div()
            .flex()
            .items_center()
            .gap(px(24.0))
            .children(picture)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(6.0))
                    .child(div().text_color(skin.muted).child(about.folder.clone()))
                    .child(
                        div()
                            .debug_selector(|| "file-name".to_owned())
                            .text_size(px(20.0))
                            .line_height(px(27.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(about.name.clone()),
                    )
                    .children(state)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.0))
                            .pt(px(10.0))
                            .children(self.buttons()),
                    ),
            )
    }

    fn buttons(&self) -> Vec<Button> {
        self.offered
            .get()
            .iter()
            .map(|offered| {
                let (deeds, path) = (self.deeds.clone(), self.path.clone());
                let (deed, go_on) = (offered.deed, self.go_on.clone());
                let look = match deed {
                    FileDeed::Print => Look::Primary,
                    FileDeed::Delete => Look::Danger,
                    _ => Look::Plain,
                };

                Button::new(deed.label(), deed.label())
                    .icon(deed.icon())
                    .look(look)
                    .refused(offered.refused.clone())
                    .on_press(move |window, cx| {
                        let go_on = go_on.clone();
                        let on_done =
                            Rc::new(
                                move |became, window: &mut Window, cx: &mut App| match became {
                                    Became::Renamed(path) => go_on(Some(path), window, cx),
                                    Became::Gone => go_on(None, window, cx),
                                },
                            );

                        deeds.does(deed, vec![path.clone()], on_done, window, cx);
                    })
            })
            .collect()
    }
}

fn tell(session: &Session, path: &FilePath) -> Told {
    match session.files().item(path) {
        Some(item) => Ok(AboutFile::of(
            session,
            item,
            PICTURE_PIXELS,
            since_the_epoch(),
            seconds_east,
        )),
        None => Err(FileBlank::of_one(session, path)),
    }
}

impl Render for About {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let folder = self.path.parent().unwrap_or_default();
        let go_on = self.go_on.clone();

        let back = div().flex().ml(px(-BARE_PADDING)).child(
            Button::new("back", format!("← {}", folder.title()))
                .look(Look::Bare)
                .focus(&self.back)
                .on_press(move |window, cx| go_on(None, window, cx)),
        );

        let below: Vec<AnyElement> = match &self.told {
            Ok(about) => vec![
                self.head(about, skin).into_any_element(),
                sections(&about.sections, window, skin).into_any_element(),
                self.check.clone().into_any_element(),
            ],

            Err(blank) => blank
                .iter()
                .map(|blank| {
                    let connection = &self.deeds.controls.connection;

                    nothing_to_show(blank, connection, &self.deeds.sending, &folder)
                        .into_any_element()
                })
                .collect(),
        };

        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(back)
            .children(below)
    }
}
