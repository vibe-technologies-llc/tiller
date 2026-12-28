use leptos::prelude::*;
use tiller_client::{OverviewRow, Phase, PrinterElsewhere};
use web_sys::Url;

use crate::{
    browser::{forget, is_protected, keep_as, kept_as, seconds_east, since_the_epoch},
    error::LinkError,
    link::{Feed, Link, Standing, expect_link, saved_identity},
    parts::{
        button::{Button, Look},
        icon::{Glyph, Icon},
        progress::Progress,
        text_field::TextField,
        toast::Toasts,
        toned,
    },
};

const SAVED: &str = "tiller-printers";
const INVALID: &str = "Enter the printer’s http or https address without a login.";
const MIXED: &str =
    "This secure page cannot watch a printer over http. Open its website or add its https address.";
const UNREACHABLE: &str = "Check the address and open the printer’s website. To watch it here, allow this page’s address on that printer.";
const STOCK: &str =
    "For Moonraker without a website, use the desktop app to sign in or control this printer.";

#[derive(Clone, Copy)]
pub struct Printers {
    pub name: Signal<String>,
    others: RwSignal<Vec<Printer>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Printer {
    name: String,
    address: String,
}

fn address(text: &str) -> Option<String> {
    let text = text.trim();
    let full = if text.contains("://") {
        text.to_owned()
    } else {
        format!("http://{text}")
    };
    let url = Url::new(&full).ok()?;

    if !matches!(url.protocol().as_str(), "http:" | "https:")
        || !url.username().is_empty()
        || !url.password().is_empty()
        || url.host().is_empty()
        || !url.search().is_empty()
        || !url.hash().is_empty()
        || url.origin() == location().origin().ok()?
    {
        return None;
    }

    Some(format!(
        "{}{}",
        url.origin(),
        url.pathname().trim_end_matches('/')
    ))
}

impl Printers {
    pub fn new(name: Signal<String>) -> Self {
        let mut others = Vec::new();

        for line in kept_as(SAVED).unwrap_or_default().lines() {
            if let Some((name, url)) = line.split_once('\t')
                && let Some(address) = address(url)
                && !others
                    .iter()
                    .any(|printer: &Printer| printer.address == address)
            {
                others.push(Printer {
                    name: name.to_owned(),
                    address,
                });
            }
        }

        Self {
            name,
            others: RwSignal::new(others),
        }
    }

    #[cfg(test)]
    pub fn only_this_and(others: &[(&str, &str)]) -> Self {
        let others = others
            .iter()
            .map(|(name, address)| Printer {
                name: (*name).to_owned(),
                address: (*address).to_owned(),
            })
            .collect();

        Self {
            name: Signal::stored("This one".to_owned()),
            others: RwSignal::new(others),
        }
    }

    pub fn several(self) -> bool {
        !self.others.read().is_empty()
    }

    pub fn elsewhere(self) -> Vec<PrinterElsewhere> {
        self.others
            .read_untracked()
            .iter()
            .map(|printer| PrinterElsewhere {
                key: printer.address.clone(),
                name: printer.name.clone(),
            })
            .collect()
    }

    fn keep(self) {
        let text = self
            .others
            .read_untracked()
            .iter()
            .map(|printer| format!("{}\t{}", printer.name, printer.address))
            .collect::<Vec<_>>()
            .join("\n");

        keep_as(SAVED, &text);
    }

    fn remove(self, url: &str) {
        self.others
            .update(|others| others.retain(|printer| printer.address != url));
        forget(&saved_identity(url));
        self.keep();
    }
}

#[component]
pub fn Overview() -> impl IntoView {
    let printers = expect_context::<Printers>();
    let link = expect_link();
    let toasts = expect_context::<Toasts>();

    view! {
        <h1>{OverviewRow::TITLE}</h1>
        <p>{move || OverviewRow::header_stop(&printers.name.read())}</p>
        <div class="printer-grid">
            <Tile name=printers.name address="/".to_owned() link=Some(link) />
            <For each=move || printers.others.get() key=|printer| printer.address.clone() let(printer)>
                {
                    let watch = !(is_protected() && printer.address.starts_with("http:"));
                    let link = watch.then(|| Link::watch(&printer.address, toasts));

                    view! { <Tile name=Signal::stored(printer.name) address=printer.address link /> }
                }
            </For>
        </div>
        <Adding />
    }
}

#[component]
fn Adding() -> impl IntoView {
    let printers = expect_context::<Printers>();
    let name = RwSignal::new(String::new());
    let typed = RwSignal::new(String::new());
    let problem = RwSignal::new(None::<String>);

    let add = move |()| {
        let Some(address) = address(&typed.read_untracked()) else {
            problem.set(Some(INVALID.to_owned()));
            return;
        };

        if printers
            .others
            .read_untracked()
            .iter()
            .any(|printer| printer.address == address)
        {
            problem.set(Some("This printer is already here.".to_owned()));
            return;
        }

        let label = name.get_untracked();
        let label = label.trim().replace(['\t', '\n', '\r'], " ");
        let label = if label.is_empty() {
            address.clone()
        } else {
            label
        };

        printers.others.update(|others| {
            others.push(Printer {
                name: label,
                address,
            });
        });
        printers.keep();
        name.set(String::new());
        typed.set(String::new());
        problem.set(None);
    };

    view! {
        <section class="card">
            <div class="card-head"><h2>"Add a printer"</h2></div>
            <div class="card-body">
                <p>"Only this browser remembers these printers. Each printer keeps its own sign-in."</p>
                <div class="printer-form">
                    <TextField label="Name" value=name on_type=move |text| name.set(text) on_enter=add />
                    <TextField label="Address" placeholder="http://printer.local:7125" value=typed problem
                        on_type=move |text| { typed.set(text); problem.set(None); } on_enter=add />
                    <Button label="Add a printer" icon=Icon::Plus look=Look::Primary on_press=add />
                </div>
            </div>
        </section>
    }
}

fn advice(standing: Standing) -> Option<&'static str> {
    match standing {
        Standing::Connected | Standing::Connecting { after: None } => None,
        Standing::Waiting {
            problem: LinkError::AnotherPrinter,
            ..
        }
        | Standing::Connecting {
            after: Some(LinkError::AnotherPrinter),
        } => Some(
            "This looks like a different printer. Check the address before removing and adding it again.",
        ),
        _ => Some(UNREACHABLE),
    }
}

fn follow(link: Link) -> Memo<OverviewRow> {
    let since = since_the_epoch();

    link.follow(Feed::Printer, move |session| {
        OverviewRow::of(session, since, seconds_east)
    })
}

#[component]
fn Tile(name: Signal<String>, address: String, link: Option<Link>) -> impl IntoView {
    let printers = expect_context::<Printers>();
    let other = address != "/";
    let row = link.map(follow);
    let stock = link.map(|link| {
        link.follow(Feed::Printer, |session| {
            matches!(session.phase(), Phase::Live | Phase::Waiting)
                && !session.has_component("tiller")
        })
    });
    let here = if other {
        address.clone()
    } else {
        location().origin().unwrap_or_default()
    };
    let remove = address.clone();
    let problem = move || {
        if !other {
            return None;
        }
        match link {
            None => Some(MIXED),
            Some(link) => advice(link.standing().get())
                .or_else(|| stock.is_some_and(|stock| stock.get()).then_some(STOCK)),
        }
    };

    view! {
        <section class="card printer-tile" aria-label=name>
            <div class="card-head">
                <h2><a class="link" href=address rel="noreferrer" aria-label=move || OverviewRow::open(&name.read())>
                    <Glyph icon=Icon::Printer /> {name}
                </a></h2>
                {other.then(|| view! {
                    <Button label="Remove" spoken=Signal::derive(move || Some(format!("Remove {}", name.get())))
                        look=Look::Bare on_press=move |()| printers.remove(&remove) />
                })}
            </div>
            <div class="card-body">
                <p class="printer-address">{here}</p>
                <p class="state" role="status" data-tone=move || row.map_or("warning",|row| toned(row.read().tone))>
                    {move || row.map_or("Not connected", |row| row.read().state)}
                </p>
                <button class="stop" type="button" disabled=link.is_none()
                    aria-disabled=move || row.is_none_or(|row| row.read().stop_refused.is_some()).then_some("true")
                    on:click=move |_| { if let Some(link) = link { link.stop_named(OverviewRow::stop(&name.read_untracked())); } }>
                    <Glyph icon=Icon::Stop /> {move || OverviewRow::stop(&name.read())}
                </button>
                {move || row.and_then(|row| {
                    let words = row.read().words.clone();
                    (!words.is_empty()).then(|| view! { <p>{words}</p> })
                })}
                {move || problem().map(|words| view! { <p>{words}</p> })}
                {row.map(|row| view! { <Readings row /> })}
            </div>
        </section>
    }
}

#[component]
fn Readings(row: Memo<OverviewRow>) -> impl IntoView {
    let job = Memo::new(move |_| row.read().job.clone());
    let temperatures = Memo::new(move |_| row.read().temperatures.clone());

    view! {
        {move || job.get().map(|job| {
            let left = OverviewRow::left(&job);

            view! {
                <p>{job.name}</p>
                <Progress label="Print" fraction=job.progress shown=job.share.clone() tone=job.tone />
                <p class="printer-reading number"><span>{job.share}</span><span>{left}</span></p>
            }
        })}
        {move || temperatures.get().into_iter().map(|(name, reading)| view! {
            <p class="printer-reading"><span>{name}</span><span class="number">{reading}</span></p>
        }).collect_view()}
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tiller_client::{Action, Session};

    use super::*;
    use crate::{bench::Bench, controls::Controls};

    #[test]
    fn overview_switching_drops_the_question_and_keeps_each_call_with_its_printer() {
        let open = Bench::with(
            json!({"print_stats":{"state":"printing","filename":"boat.gcode"},"pause_resume":{"is_paused":false}}),
        );
        let other = Bench::watching(json!({"print_stats":{"state":"standby"}}));
        let first = follow(open.link);
        let second = follow(other.link);
        let controls = Controls::new(open.link);

        assert_eq!(first.read_untracked().state, "Printing");
        assert_eq!(second.read_untracked().state, "Ready");

        controls.press(&Action::Cancel, RwSignal::new(None));

        assert!(controls.question().is_some());

        let paused = open.link.press(&Action::Pause).unwrap();

        controls.leave_printer();
        controls.answer_yes();
        other.report(&json!({"print_stats":{"state":"printing","filename":"cover.gcode"}}));
        other.link.stop_named(OverviewRow::stop("Bench"));

        assert_eq!(
            second.read_untracked().job.as_ref().unwrap().name,
            "cover.gcode"
        );
        assert_eq!(
            other
                .answer_everything()
                .into_iter()
                .map(|(name, _)| name)
                .collect::<Vec<_>>(),
            ["printer.emergency_stop"]
        );
        assert!(paused.outcome().is_none());
        assert_eq!(
            open.answer_everything()
                .into_iter()
                .map(|(name, _)| name)
                .collect::<Vec<_>>(),
            ["printer.print.pause"]
        );
        assert!(paused.outcome().unwrap().is_ok());

        other.link.change(Session::closed);
        open.report(&json!({"pause_resume":{"is_paused":true}}));

        assert_eq!(first.read_untracked().state, "Paused");
        assert_eq!(second.read_untracked().state, "Not connected");
        assert!(second.read_untracked().job.is_none());
        assert!(second.read_untracked().stop_refused.is_some());
    }
}
