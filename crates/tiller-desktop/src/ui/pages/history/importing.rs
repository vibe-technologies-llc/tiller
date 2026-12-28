use gpui::{
    App, Context, Entity, FocusHandle, Focusable as _, IntoElement, Render, Subscription, Task,
    Window, div, prelude::*, px,
};
use tiller_client::PrintImport;

use crate::ui::{
    controls::Controls,
    parts::{
        button::{Button, Look},
        labelled::Labelled,
        text_field::{TextField, TextFieldEvent},
    },
    skin::Skin,
};

const GAP: f32 = 16.0;

pub struct Importing {
    controls: Controls,
    address: Entity<TextField>,
    api_key: Entity<TextField>,
    problem: Option<String>,
    came: Option<Vec<String>>,
    close: FocusHandle,
    asking: Option<Task<()>>,
    _typing: [Subscription; 2],
}

pub fn open(controls: &Controls, window: &mut Window, cx: &mut App) {
    let dialog = cx.new(|cx| Importing::new(controls.clone(), window, cx));
    let first = dialog.read(cx).address.focus_handle(cx);

    controls.overlays.update(cx, |overlays, cx| {
        overlays.open(PrintImport::TITLE, dialog, &first, window, cx);
    });
}

impl Importing {
    fn new(controls: Controls, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let address = cx.new(|cx| {
            TextField::new(
                PrintImport::ADDRESS,
                PrintImport::ADDRESS_EXAMPLE,
                window,
                cx,
            )
        });
        let api_key = cx.new(|cx| TextField::new(PrintImport::API_KEY, "", window, cx).masked());

        let typing = [&address, &api_key].map(|field| {
            cx.subscribe_in(field, window, |dialog, _, event, window, cx| match event {
                TextFieldEvent::Submitted => dialog.import(window, cx),
                TextFieldEvent::Left => {}

                TextFieldEvent::Changed => {
                    dialog.problem = None;
                    cx.notify();
                }
            })
        });

        Self {
            controls,
            address,
            api_key,
            problem: None,
            came: None,
            close: cx.focus_handle().tab_stop(true),
            asking: None,
            _typing: typing,
        }
    }

    fn import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.asking.is_some() {
            return;
        }

        cx.notify();

        let entered = PrintImport {
            address: self.address.read(cx).text().to_owned(),
            api_key: self.api_key.read(cx).text().to_owned(),
        };
        let Some(call) = entered.call() else {
            self.problem = Some(PrintImport::NO_ADDRESS.to_owned());
            window.focus(&self.address.focus_handle(cx), cx);
            return;
        };

        let asked = self
            .controls
            .connection
            .update(cx, |connection, _| connection.ask(&call));
        let asked = match asked {
            Ok(asked) => asked,

            Err(problem) => {
                self.problem = Some(tiller_client::format::sentence(&problem.to_string()));
                return;
            }
        };

        self.problem = None;
        self.asking = Some(cx.spawn_in(window, async move |this, cx| {
            let answer = asked.answer().await;

            let _the_dialog_may_be_gone = this.update_in(cx, |dialog, window, cx| {
                dialog.asking = None;
                cx.notify();

                match answer {
                    Ok(imported) => {
                        dialog.came = Some(PrintImport::what_came(&imported));
                        window.focus(&dialog.close, cx);
                    }

                    Err(problem) => {
                        dialog.problem = Some(PrintImport::problem(&problem));
                        window.focus(&dialog.address.focus_handle(cx), cx);
                    }
                }
            });
        }));
    }

    fn close(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.controls
            .overlays
            .update(cx, |overlays, cx| overlays.close(window, cx));
    }
}

impl Render for Importing {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let (sent, closed) = (cx.entity(), cx.entity());
        let page = || div().flex().flex_col().gap(px(GAP));
        let buttons = || div().flex().justify_end().gap(px(8.0));

        let close = move |window: &mut Window, cx: &mut App| {
            closed.update(cx, |dialog, cx| dialog.close(window, cx));
        };

        if let Some(came) = &self.came {
            let lines = came
                .iter()
                .map(|line| div().debug_selector(|| line.clone()).child(line.clone()));

            return page().children(lines).child(
                buttons().child(
                    Button::new("close", PrintImport::CLOSE)
                        .look(Look::Primary)
                        .focus(&self.close)
                        .on_press(close),
                ),
            );
        }

        page()
            .child(div().text_color(skin.muted).child(PrintImport::ABOUT))
            .child(
                Labelled::new(PrintImport::ADDRESS, &self.address)
                    .problem(self.problem.clone())
                    .help(PrintImport::ADDRESS_HELP),
            )
            .child(
                Labelled::new(PrintImport::API_KEY, &self.api_key).help(PrintImport::API_KEY_HELP),
            )
            .child(
                buttons()
                    .child(Button::new("back", PrintImport::BACK).on_press(close))
                    .child(
                        Button::new("import", PrintImport::SEND)
                            .look(Look::Primary)
                            .busy(self.asking.is_some())
                            .on_press(move |window, cx| {
                                sent.update(cx, |dialog, cx| dialog.import(window, cx));
                            }),
                    ),
            )
    }
}
