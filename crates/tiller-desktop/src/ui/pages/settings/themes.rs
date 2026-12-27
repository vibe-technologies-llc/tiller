use std::{fs::File, io::Read as _, path::Path};

use gpui::{
    App, Context, Div, Entity, IntoElement, PathPromptOptions, Render, Role, SharedString,
    Stateful, Task, Window, div, prelude::*, px,
};
use tiller_client::{
    Notice, ShownThemes, ThemeChoice, ThemeDeed, ThemeForm, ThemeRow, file_name_of_a_theme,
    take_in_a_theme,
};
use tiller_theme::Theme;

use super::{form_dialog, quiet, units::why_nothing_is_kept};
use crate::{
    connection::{Feed, Heard, Watch},
    desk::Desk,
    folders,
    ui::{
        controls::Controls,
        parts::{
            button::Button,
            card::Card,
            choice::Choice,
            icon::{Glyph, Icon},
            menu::{Menu, MenuItem, Trigger},
            reach::Reach,
            sight::KeepsInSight as _,
        },
        skin::{Skin, is_dark_around, paint},
    },
};

pub struct ThemesCard {
    desk: Entity<Desk>,
    controls: Controls,
    is_dark_around: bool,
    shown: ShownThemes,
    menus: Vec<(ThemeRow, Entity<Menu>)>,
    refused: Watch<Option<SharedString>>,
    carrying: Task<()>,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl ThemesCard {
    pub fn new(desk: Entity<Desk>, controls: Controls, cx: &mut Context<Self>) -> Self {
        cx.observe(&desk, |card, _, cx| card.look_again(cx))
            .detach();
        cx.subscribe(&controls.connection, |card, _, Heard(changes), cx| {
            if Feed::Printer.is_touched_by(changes) {
                card.look_again(cx);
            }
        })
        .detach();

        let is_dark_around = true;

        Self {
            shown: themes_of(&desk, &controls, is_dark_around, cx),
            refused: why_nothing_is_kept(&controls, cx),
            desk,
            controls,
            is_dark_around,
            menus: Vec::new(),
            carrying: Task::ready(()),
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    #[cfg(test)]
    pub fn shown(&self) -> &ShownThemes {
        &self.shown
    }

    fn look_again(&mut self, cx: &mut Context<Self>) {
        let shown = themes_of(&self.desk, &self.controls, self.is_dark_around, cx);

        if self.shown != shown {
            self.shown = shown;
            cx.notify();
        }
    }

    fn choose(&self, choice: ThemeChoice, cx: &mut Context<Self>) {
        let mut look = self.desk.read(cx).look().clone();

        look.choose(choice, self.is_dark_around);
        self.desk
            .update(cx, |desk, cx| desk.take_the_look(look, cx));
    }

    pub fn pick(&self, row: &ThemeRow, cx: &mut Context<Self>) {
        let mut look = self.desk.read(cx).look().clone();

        if let Some(for_all) = look.pick(&row.id, &row.theme) {
            self.controls.connection.update(cx, |connection, cx| {
                connection.press(&for_all, cx);
            });
        } else {
            self.desk
                .update(cx, |desk, cx| desk.take_the_look(look, cx));
        }
    }

    fn carry_out(
        &mut self,
        deed: ThemeDeed,
        row: &ThemeRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match deed {
            ThemeDeed::Change => {
                form_dialog::open(&self.controls, ThemeForm::of(row), window, cx);
            }

            ThemeDeed::Copy => {
                let form = self
                    .controls
                    .connection
                    .read(cx)
                    .read(|session| ThemeForm::like(session, row));

                form_dialog::open(&self.controls, form, window, cx);
            }

            ThemeDeed::Export => self.export(row.theme.clone(), cx),

            ThemeDeed::Delete => {
                if let Some(deletion) = &row.deletion {
                    self.controls.press(deletion, |_, _| {}, window, cx);
                }
            }
        }
    }

    fn import(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Import".into()),
        });

        self.carrying = cx.spawn(async move |this, cx| {
            let Ok(chosen) = chosen.await else {
                return;
            };
            let read = match chosen {
                Ok(Some(paths)) => {
                    let reading = async move { paths.first().map(|path| read_a_file(path)) };

                    cx.background_executor().spawn(reading).await
                }

                Ok(None) => None,
                Err(problem) => Some(Err(problem.to_string())),
            };

            let _the_page_may_be_gone = this.update(cx, |card, cx| match read {
                Some(Ok(file)) => card.take_in(&file, cx),
                Some(Err(words)) => card.tell(ShownThemes::NOT_IMPORTED.to_owned(), words, cx),
                None => {}
            });
        });
    }

    pub fn take_in(&self, file: &[u8], cx: &mut Context<Self>) {
        let taken = self
            .controls
            .connection
            .read(cx)
            .read(|session| take_in_a_theme(session, file));

        match taken {
            Ok(deed) => self.controls.connection.update(cx, |connection, cx| {
                connection.press(&deed.action(), cx);
            }),

            Err(words) => self.tell(ShownThemes::NOT_IMPORTED.to_owned(), words, cx),
        }
    }

    fn export(&mut self, theme: Theme, cx: &mut Context<Self>) {
        let name = file_name_of_a_theme(&theme.name);
        let place = cx.prompt_for_new_path(&folders::downloads(), Some(&name));

        self.carrying = cx.spawn(async move |this, cx| {
            let Ok(place) = place.await else {
                return;
            };
            let title = ShownThemes::not_saved(&theme);

            let written = match place {
                Ok(Some(into)) => {
                    let writing = async move { write_a_file(&theme, &into) };

                    cx.background_executor().spawn(writing).await
                }

                Ok(None) => Ok(()),
                Err(problem) => Err(problem.to_string()),
            };

            let _the_page_may_be_gone = this.update(cx, |card, cx| {
                if let Err(words) = written {
                    card.tell(title, words, cx);
                }
            });
        });
    }

    fn tell(&self, title: String, words: String, cx: &mut Context<Self>) {
        self.controls.connection.update(cx, |_, cx| {
            cx.emit(Notice { title, words });
        });
    }

    fn follow_the_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut kept = std::mem::take(&mut self.menus);

        self.menus = self
            .shown
            .rows
            .clone()
            .into_iter()
            .map(|row| {
                let known = kept.iter().position(|(known, _)| known.id == row.id);

                let menu = match known.map(|index| kept.swap_remove(index)) {
                    Some((known, menu)) if known == row => return (row, menu),
                    Some((known, menu)) if known.name == row.name => menu,
                    _ => cx.new(|cx| {
                        Menu::new(
                            row.deeds_label(),
                            Trigger::Bare,
                            |_, _| {
                                div()
                                    .p(px(8.0))
                                    .child(Glyph::new(Icon::Deeds))
                                    .into_any_element()
                            },
                            window,
                            cx,
                        )
                    }),
                };
                let items = Self::items_of(&row, cx);

                menu.update(cx, |menu, cx| menu.offer(items, cx));
                (row, menu)
            })
            .collect();
    }

    fn items_of(row: &ThemeRow, cx: &Context<Self>) -> Vec<MenuItem> {
        row.deeds()
            .into_iter()
            .map(|deed| {
                let (card, row) = (cx.weak_entity(), row.clone());

                MenuItem::new(deed.label(), move |window, cx| {
                    let _the_page_may_be_gone =
                        card.update(cx, |card, cx| card.carry_out(deed, &row, window, cx));
                })
                .icon(deed.icon())
            })
            .collect()
    }
}

fn themes_of(
    desk: &Entity<Desk>,
    controls: &Controls,
    is_dark_around: bool,
    cx: &App,
) -> ShownThemes {
    let look = desk.read(cx).look();

    controls
        .connection
        .read(cx)
        .read(|session| ShownThemes::of(Some(session), look, is_dark_around))
}

fn read_a_file(path: &Path) -> Result<Vec<u8>, String> {
    let mut file = Vec::new();
    let one_too_many = Theme::LARGEST_FILE as u64 + 1;

    File::open(path)
        .and_then(|opened| opened.take(one_too_many).read_to_end(&mut file))
        .map_err(|problem| problem.to_string())?;

    Ok(file)
}

fn write_a_file(theme: &Theme, into: &Path) -> Result<(), String> {
    let text = theme.to_toml().map_err(|problem| problem.to_string())?;

    std::fs::write(into, text).map_err(|problem| problem.to_string())
}

pub fn theme_line(
    row: &ThemeRow,
    refused: Option<SharedString>,
    on_pick: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let skin = Skin::of(cx);
    let id = SharedString::from(format!("theme {}", row.id));
    let mut reach = Reach::of(&id.clone().into(), None, refused.as_ref(), window, cx);
    let selector = id.to_string();

    let colours = row
        .swatch()
        .map(|colour| div().w(px(12.0)).h_full().bg(paint(colour)));
    let mark = Glyph::new(Icon::Check).colour(skin.accent);

    div()
        .id(id)
        .debug_selector(|| selector)
        .keeps_in_sight(&reach.focus)
        .role(Role::Button)
        .aria_label(row.spoken())
        .aria_toggled(row.is_picked.into())
        .relative()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(12.0))
        .min_h(px(48.0))
        .pl(px(6.0))
        .pr(px(12.0))
        .py(px(6.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(skin.clear())
        .when(row.is_picked, |line| {
            line.border_color(skin.border).bg(skin.raised)
        })
        .focus_visible(|line| skin.ring(line))
        .child(
            div()
                .flex()
                .flex_none()
                .h(px(36.0))
                .overflow_hidden()
                .rounded(px(4.0))
                .border_1()
                .border_color(skin.border)
                .children(colours),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(row.name.clone())
                .child(quiet(row.words.clone(), skin))
                .children(row.faint.map(|words| {
                    div()
                        .text_size(px(13.0))
                        .text_color(skin.warning)
                        .child(words)
                })),
        )
        .when(row.is_picked, |line| line.child(mark))
        .children(reach.told.take())
        .map(|line| match refused {
            Some(reason) => reach.explain(line.text_color(skin.muted), reason),

            None => line
                .cursor_pointer()
                .hover(|line| line.bg(skin.hover))
                .on_click(move |_, window, cx| on_pick(window, cx)),
        })
}

impl Render for ThemesCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let is_dark_around = is_dark_around(window);

        if self.is_dark_around != is_dark_around {
            self.is_dark_around = is_dark_around;
            self.shown = themes_of(&self.desk, &self.controls, is_dark_around, cx);
        }

        self.follow_the_rows(window, cx);

        let skin = Skin::of(cx);
        let refused = self.shown.refused.clone().map(SharedString::from);
        let choice = self.desk.read(cx).look().choice();
        let chosen = ThemeChoice::ALL
            .iter()
            .position(|one| *one == choice)
            .unwrap_or_default();

        let card = cx.entity();
        let choices = Choice::new(
            "theme-choice",
            ThemeChoice::LABEL,
            ThemeChoice::ALL.map(ThemeChoice::label),
            chosen,
            move |index, _, cx| {
                card.update(cx, |card, cx| card.choose(ThemeChoice::ALL[index], cx));
            },
        )
        .segmented();
        let lines: Vec<_> = self
            .menus
            .iter()
            .map(|(row, menu)| {
                let (card, picked) = (cx.entity(), row.clone());
                let on_pick = move |_: &mut Window, cx: &mut App| {
                    card.update(cx, |card, cx| card.pick(&picked, cx));
                };

                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(theme_line(row, refused.clone(), on_pick, window, cx))
                    .child(menu.clone())
            })
            .collect();

        let importing = cx.entity();
        let import = Button::new("import", ShownThemes::IMPORT)
            .icon(Icon::Upload)
            .refused(self.refused.get().clone())
            .on_press(move |_, cx| importing.update(cx, Self::import));

        Card::new(ShownThemes::TITLE)
            .said_once(refused)
            .child(div().flex().child(choices))
            .child(quiet(self.shown.words, skin))
            .child(
                div()
                    .id("themes")
                    .role(Role::List)
                    .aria_label(ShownThemes::TITLE)
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .children(lines),
            )
            .child(div().flex().child(import))
    }
}
