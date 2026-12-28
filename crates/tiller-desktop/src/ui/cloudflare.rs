use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Task, Window,
    div, prelude::*, px,
};
use tiller_client::{CloudflarePass, CloudflareSignIn, format};
use tiller_link::{Address, SignIn, WayBack};

use crate::{
    browser::open_in_the_browser,
    desk::Desk,
    preferences::SavedPrinter,
    ui::{
        controls::question_body,
        overlays::Overlays,
        parts::{
            button::{Button, Look},
            icon::Icon,
        },
        setback::Setback,
        skin::Skin,
    },
};

pub enum CloudflareEvent {
    SignedIn(CloudflarePass),
    GivenUp,
}

pub struct SigningInAway {
    away: Address,
    state: State,
    back: FocusHandle,
    sign_in: Task<()>,
}

struct SigningOutAway {
    desk: Entity<Desk>,
    overlays: Entity<Overlays>,
    address: Address,
    no: FocusHandle,
}

enum State {
    Asking,
    InTheBrowser { page: String },
    SetBack { words: String },
}

impl EventEmitter<CloudflareEvent> for SigningInAway {}

impl Focusable for SigningInAway {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.back.clone()
    }
}

pub fn sign_in_at_cloudflare(
    desk: &Entity<Desk>,
    overlays: &Entity<Overlays>,
    printer: &SavedPrinter,
    window: &mut Window,
    cx: &mut App,
) {
    let address = printer.address.0.clone();
    let away = printer.outside().unwrap_or(&address).clone();
    let signing = cx.new(|cx| SigningInAway::new(away, cx));
    let first = signing.focus_handle(cx);
    let (desk, around) = (desk.clone(), overlays.clone());

    window
        .subscribe(&signing, cx, move |_, event, window, cx| {
            around.update(cx, |overlays, cx| overlays.close(window, cx));

            if let CloudflareEvent::SignedIn(pass) = event {
                desk.update(cx, |desk, cx| {
                    desk.sign_in_at_cloudflare(&address, pass.clone(), cx);
                });
            }
        })
        .detach();
    overlays.update(cx, |overlays, cx| {
        overlays.open(CloudflareSignIn::SIGN_IN, signing, &first, window, cx);
    });
}

pub fn ask_before_leaving_cloudflare(
    desk: &Entity<Desk>,
    overlays: &Entity<Overlays>,
    printer: &SavedPrinter,
    window: &mut Window,
    cx: &mut App,
) {
    let question = cx.new(|cx| SigningOutAway {
        desk: desk.clone(),
        overlays: overlays.clone(),
        address: printer.address.0.clone(),
        no: cx.focus_handle().tab_stop(true),
    });
    let first = question.read(cx).no.clone();

    overlays.update(cx, |overlays, cx| {
        overlays.open(
            format!("{} for {}?", CloudflareSignIn::SIGN_OUT, printer.name),
            question,
            &first,
            window,
            cx,
        );
    });
}

impl SigningInAway {
    pub fn new(away: Address, cx: &mut Context<Self>) -> Self {
        Self {
            sign_in: Self::begin(away.clone(), cx),
            away,
            state: State::Asking,
            back: cx.focus_handle().tab_stop(true),
        }
    }

    fn begin(away: Address, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let signed_in = match SignIn::start(away, WayBack::Loopback, SignIn::LASTS) {
                Err(problem) => Err(problem),

                Ok(sign_in) => {
                    if let Some(page) = sign_in.page().await {
                        let _the_dialog_may_be_gone = this.update(cx, |form, cx| {
                            open_in_the_browser(&page, cx);
                            form.state = State::InTheBrowser { page };
                            cx.notify();
                        });
                    }

                    sign_in.finish().await
                }
            };

            let _the_dialog_may_be_gone = this.update(cx, |form, cx| match signed_in {
                Ok(pass) => cx.emit(CloudflareEvent::SignedIn(pass)),

                Err(problem) => {
                    form.state = State::SetBack {
                        words: format::sentence(&problem.to_string()),
                    };
                    cx.notify();
                }
            });
        })
    }

    fn begin_again(&mut self, cx: &mut Context<Self>) {
        self.state = State::Asking;
        self.sign_in = Self::begin(self.away.clone(), cx);
        cx.notify();
    }
}

impl Render for SigningInAway {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let form = cx.entity();
        let again = form.clone();

        let (words, press) = match &self.state {
            State::Asking => (
                div().child(CloudflareSignIn::ASKING).into_any_element(),
                None,
            ),

            State::InTheBrowser { page } => {
                let page = page.clone();
                let open_again = Button::new("open-again", CloudflareSignIn::OPEN_AGAIN)
                    .on_press(move |_, cx| open_in_the_browser(&page, cx));

                (
                    div().child(CloudflareSignIn::BROWSER).into_any_element(),
                    Some(open_again),
                )
            }

            State::SetBack { words } => {
                let try_again = Button::new("sign-in-again", CloudflareSignIn::AGAIN)
                    .look(Look::Primary)
                    .on_press(move |_, cx| again.update(cx, Self::begin_again));

                (
                    Setback::new(Icon::Warning, words.clone(), "").into_any_element(),
                    Some(try_again),
                )
            }
        };

        div().flex().flex_col().gap(px(16.0)).child(words).child(
            div()
                .flex()
                .flex_wrap()
                .justify_end()
                .gap(px(8.0))
                .child(
                    Button::new("back", "Back")
                        .focus(&self.back)
                        .on_press(move |_, cx| {
                            form.update(cx, |_, cx| cx.emit(CloudflareEvent::GivenUp));
                        }),
                )
                .children(press),
        )
    }
}

impl Render for SigningOutAway {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let overlays = self.overlays.clone();
        let asked = cx.entity();

        let no = Button::new("no", "Stay signed in")
            .focus(&self.no)
            .on_press(move |window, cx| {
                overlays.update(cx, |overlays, cx| overlays.close(window, cx));
            });
        let yes = Button::new("yes", CloudflareSignIn::SIGN_OUT)
            .look(Look::Danger)
            .on_press(move |window, cx| {
                asked.update(cx, |asked, cx| {
                    asked
                        .overlays
                        .update(cx, |overlays, cx| overlays.close(window, cx));
                    asked.desk.update(cx, |desk, cx| {
                        desk.sign_out_at_cloudflare(&asked.address, cx);
                    });
                });
            });

        question_body(CloudflareSignIn::FORGOTTEN, no, yes, Skin::of(cx))
    }
}
