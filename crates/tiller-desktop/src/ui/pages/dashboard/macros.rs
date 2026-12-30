use gpui::{
    App, Context, Entity, Focusable as _, IntoElement, Pixels, Render, Role, SharedString, Window,
    div, prelude::*, px,
};
use tiller_client::{DashboardCard, FileDeed, Macro, MacroForm, MacroList, Subject};
use tiller_protocol::objects;

use super::{fold, follow_what_there_is, grid, old_tag};
use crate::{
    connection::{Connection, Feed, Watch},
    desk::Desk,
    ui::{
        controls::{ActionButton, Controls},
        parts::{
            button::{Button, Look},
            card::Card,
            icon::{Glyph, Icon},
            kept::Kept,
            labelled::Labelled,
            room::follow_the_width,
            text_field::{TextField, TextFieldEvent},
            tooltip::Tooltip,
        },
        skin::Skin,
    },
};

const FIELDS_IN_A_ROW: u16 = 3;
const TWO_ABREAST_FROM: f32 = 560.0;
const RUN: &str = "Run";
const RUN_WIDTH: f32 = 72.0;

pub struct MacrosCard {
    controls: Controls,
    desk: Entity<Desk>,
    macros: Watch<Vec<Macro>>,
    is_old: Watch<bool>,
    list: MacroList,
    search: Option<Entity<TextField>>,
    is_two_abreast: bool,
    pub rows: Vec<Kept<MacroRow>>,
}

pub struct MacroRow {
    known: Macro,
    desk: Entity<Desk>,
    form: MacroForm,
    fields: Vec<Entity<TextField>>,
    run: Entity<ActionButton>,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl MacrosCard {
    pub fn new(controls: Controls, desk: Entity<Desk>, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;

        Self {
            macros: follow_the_macros(connection, cx),
            is_old: Watch::new(connection, Feed::Printer, cx, |session| {
                session.known().old_since.is_some()
            }),
            list: MacroList::default(),
            search: None,
            is_two_abreast: false,
            rows: Vec::new(),
            controls,
            desk,
        }
    }

    fn fit_into(&mut self, width: Pixels, cx: &mut Context<Self>) {
        let is_two_abreast = width >= px(TWO_ABREAST_FROM);

        if self.is_two_abreast != is_two_abreast {
            self.is_two_abreast = is_two_abreast;
            cx.notify();
        }
    }

    fn search(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<TextField> {
        self.search
            .get_or_insert_with(|| {
                let field =
                    cx.new(|cx| TextField::new(MacroList::SEARCH, MacroList::SEARCH, window, cx));

                cx.subscribe(&field, |card, field, event, cx| {
                    if *event == TextFieldEvent::Changed {
                        card.list.search_for(field.read(cx).text().to_owned());
                        cx.notify();
                    }
                })
                .detach();
                field
            })
            .clone()
    }
}

impl MacroRow {
    fn new(controls: &Controls, desk: Entity<Desk>, known: Macro, cx: &mut Context<Self>) -> Self {
        let form = MacroForm::of(&known);

        Self {
            run: cx.new(|cx| {
                ActionButton::new(controls.clone(), form.run_as_seen(), Look::Plain, cx)
                    .named(RUN, format!("{RUN} {}", known.name))
                    .filling()
            }),
            known,
            desk,
            form,
            fields: Vec::new(),
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    fn turn_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.fields.is_empty() {
            self.fields = self.parameters(window, cx);
        }

        self.form.turn_over();

        let look = if self.form.is_open() {
            Look::Primary
        } else {
            Look::Plain
        };

        self.run.update(cx, |run, cx| run.dress(look, cx));
        self.offer_what_is_seen(cx);
    }

    fn parameters(&self, window: &mut Window, cx: &mut Context<Self>) -> Vec<Entity<TextField>> {
        self.known
            .parameters
            .iter()
            .enumerate()
            .map(|(index, parameter)| {
                let field = cx.new(|cx| {
                    TextField::new(parameter.name.clone(), parameter.placeholder(), window, cx)
                });

                cx.subscribe_in(
                    &field,
                    window,
                    move |row, field, event, window, cx| match event {
                        TextFieldEvent::Changed => {
                            row.take(index, field.read(cx).text().to_owned(), cx);
                        }

                        TextFieldEvent::Submitted => row.enter(window, cx),
                        TextFieldEvent::Left => {}
                    },
                )
                .detach();
                field
            })
            .collect()
    }

    fn take(&mut self, index: usize, text: String, cx: &mut Context<Self>) {
        self.form.typed(index, text);
        self.offer_what_is_seen(cx);
    }

    fn offer_what_is_seen(&mut self, cx: &mut Context<Self>) {
        let action = self.form.run_as_seen();

        self.run
            .update(cx, |run, cx| run.turn_into(action, RUN, cx));
        cx.notify();
    }

    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.form.has_a_problem() {
            self.run.update(cx, |run, cx| run.press(window, cx));
        }
    }

    fn form(&self) -> impl IntoElement {
        let fields = self.fields.iter().enumerate().map(|(index, field)| {
            Labelled::new(self.known.parameters[index].name.clone(), field)
                .problem(self.form.problem(index))
        });

        div()
            .id("parameters")
            .role(Role::Group)
            .aria_label(format!("Parameters of {}", self.known.name))
            .pb(px(9.0))
            .child(grid(FIELDS_IN_A_ROW, fields).gap(px(12.0)))
    }
}

fn follow_the_macros(
    connection: &Entity<Connection>,
    cx: &mut Context<MacrosCard>,
) -> Watch<Vec<Macro>> {
    Watch::new(
        connection,
        Feed::Object(objects::CONFIGFILE.to_owned()),
        cx,
        MacroList::all,
    )
}

fn search_field(field: &Entity<TextField>, window: &Window, cx: &App) -> impl IntoElement + use<> {
    let skin = Skin::of(cx);
    let is_focused = field.focus_handle(cx).is_focused(window);

    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(36.0))
        .px(px(12.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(if is_focused { skin.accent } else { skin.border })
        .bg(skin.ground)
        .child(div().text_color(skin.muted).child(Glyph::new(Icon::Search)))
        .child(div().flex_1().min_w_0().child(field.clone()))
}

impl Render for MacrosCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        follow_what_there_is(
            &mut self.rows,
            &self.macros.get(),
            |row| &row.known,
            |known, cx| MacroRow::new(&self.controls, self.desk.clone(), known, cx),
            cx,
        );

        let skin = Skin::of(cx);
        let are_many = MacroList::are_many(&self.macros.get());
        let search = are_many.then(|| self.search(window, cx));

        let macros = self.macros.get();
        let shown = self.list.shown(&macros);
        let rows = self
            .rows
            .iter()
            .filter(|row| shown.contains(&row.view().read(cx).known))
            .map(|row| {
                div()
                    .min_w_0()
                    .when(row.view().read(cx).form.is_open(), Styled::col_span_full)
                    .child(row.show(window))
            });
        let card = cx.entity();
        let more = self.list.fold(&macros).map(|label| {
            fold(
                Button::new("all", label)
                    .expanded(self.list.is_unfolded())
                    .on_press(move |_, cx| {
                        card.update(cx, |card, cx| {
                            card.list.turn_over();
                            cx.notify();
                        });
                    }),
            )
        });

        Card::new(DashboardCard::Macros.title())
            .when(*self.is_old.get(), |card| card.tool(old_tag(skin)))
            .children(search.map(|field| search_field(&field, window, cx)))
            .child(
                div()
                    .id("macros")
                    .role(Role::List)
                    .aria_label("Macros")
                    .relative()
                    .child(follow_the_width(Self::fit_into, cx))
                    .child(
                        div()
                            .grid()
                            .grid_cols(if self.is_two_abreast { 2 } else { 1 })
                            .gap_x(px(32.0))
                            .children(rows),
                    ),
            )
            .children(
                self.list
                    .found_nothing(&macros)
                    .map(|words| div().text_color(skin.muted).child(words)),
            )
            .children(more)
    }
}

impl Render for MacroRow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let name = SharedString::from(self.known.name.clone());

        let is_open = self.form.is_open();
        let parameters = self.known.takes_parameters().then(|| {
            let row = cx.entity();

            Button::icon_only("open", format!("Parameters of {name}"), Icon::Settings)
                .expanded(is_open)
                .on_press(move |window, cx| {
                    row.update(cx, |row, cx| row.turn_over(window, cx));
                })
        });
        let (desk, edited) = (self.desk.clone(), self.known.name.clone());
        let edit = Button::icon_only(
            "edit",
            format!("{} {name}", FileDeed::Edit.label()),
            FileDeed::Edit.icon(),
        )
        .on_press(move |_, cx| {
            let subject = Subject::Macro {
                name: edited.clone(),
            };

            desk.update(cx, |desk, cx| desk.edit(subject, cx));
        });
        let about = div()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .id("macro-name")
                    .truncate()
                    .tooltip(Tooltip::build(name.clone(), None))
                    .child(name.clone()),
            )
            .children(self.known.description.clone().map(|words| {
                div()
                    .line_clamp(2)
                    .text_ellipsis()
                    .text_size(px(13.0))
                    .line_height(px(18.0))
                    .text_color(skin.muted)
                    .child(words)
            }));

        div()
            .id("macro")
            .debug_selector(|| format!("macro {}", self.known.name))
            .role(Role::ListItem)
            .aria_label(name)
            .w_full()
            .min_h(px(52.0))
            .py(px(7.0))
            .border_t_1()
            .border_color(skin.border)
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(about)
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(4.0))
                            .children(parameters)
                            .child(edit)
                            .child(div().ml(px(4.0)).w(px(RUN_WIDTH)).child(self.run.clone())),
                    ),
            )
            .when(is_open, |row| row.child(self.form()))
    }
}
