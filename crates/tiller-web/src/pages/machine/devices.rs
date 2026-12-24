use leptos::prelude::*;
use tiller_client::{CanRow, DeviceGroup, DeviceRow};

use crate::{
    browser::copy,
    controls::ActionButton,
    link::{Feed, expect_link},
    parts::{
        button::{Button, IconButton, Look},
        card::Card,
        icon::Icon,
    },
};

#[component]
pub fn Devices() -> impl IntoView {
    let link = expect_link();
    let groups = link.follow(Feed::Printer, DeviceGroup::all);
    let can = link.follow(Feed::Printer, CanRow::all);

    let has_any = Memo::new(move |_| !groups.read().is_empty() || !can.read().is_empty());

    let look_again = move || {
        view! {
            <IconButton
                label=DeviceGroup::LOOK_AGAIN
                icon=Icon::Restart
                on_press=move |()| link.look_for_devices_again()
            />
        }
    };
    let shown_groups = move || {
        groups
            .get()
            .into_iter()
            .map(|group| {
                view! {
                    <section class="section">
                        <h3>{group.title}</h3>
                        {(!group.blank.is_empty())
                            .then(|| view! { <p class="quiet">{group.blank}</p> })}
                        <DeviceRows rows=group.rows />
                    </section>
                }
            })
            .collect_view()
    };
    let interfaces = Memo::new(move |_| {
        can.read()
            .iter()
            .map(|row| row.interface.clone())
            .collect::<Vec<_>>()
    });

    view! {
        <Show when=move || has_any.get()>
            <Card title=DeviceGroup::TITLE tools=look_again>
                {shown_groups}
                <Show when=move || !interfaces.read().is_empty()>
                    <section class="section">
                        <h3>{CanRow::TITLE}</h3>
                        <For each=move || interfaces.get() key=Clone::clone let(interface)>
                            <CanInterface interface can />
                        </For>
                    </section>
                </Show>
            </Card>
        </Show>
    }
}

#[component]
fn DeviceRows(rows: Vec<DeviceRow>) -> impl IntoView {
    let told = RwSignal::new("");
    let rows = rows
        .into_iter()
        .map(|row| {
            let path = row.path.map(|path| {
                let label = format!("Copy {path}");
                let copied = path.clone();

                view! {
                    <span class="device-path">{path}</span>
                    <Button
                        label="Copy"
                        spoken=Some(label)
                        look=Look::Bare
                        on_press=move |()| {
                            told.set(
                                if copy(&copied) {
                                    DeviceRow::COPIED
                                } else {
                                    DeviceRow::NOT_COPIED
                                },
                            );
                        }
                    />
                }
            });

            view! {
                <li>
                    <span class="machine-row-name">{row.name}</span>
                    <span class="row-words">{row.words}</span>
                    {path}
                </li>
            }
        })
        .collect_view();

    view! {
        <ul class="device-rows">{rows}</ul>
        <span class="quiet" role="status">
            {told}
        </span>
    }
}

#[component]
fn CanInterface(interface: String, can: Memo<Vec<CanRow>>) -> impl IntoView {
    let row = Memo::new(move |_| {
        can.read()
            .iter()
            .find(|row| row.interface == interface)
            .cloned()
    });
    let button = Memo::new(move |_| row.read().as_ref().map(|row| row.deed.clone()));

    let head = move || {
        row.get().map(|row| {
            view! {
                <span class="machine-row-text">
                    <span class="machine-row-name">{row.interface}</span>
                    <span class="row-words">{row.words}</span>
                </span>
            }
        })
    };
    let look = move || {
        button.get().map(|deed| {
            view! {
                <ActionButton
                    label=deed.short_label().to_owned()
                    spoken=Some(deed.label())
                    action=deed.action()
                />
            }
        })
    };
    let found = move || {
        row.get().map(|row| {
            view! {
                <p class="quiet" role="status">
                    {row.found()}
                </p>
                <DeviceRows rows=row.boards.unwrap_or_default() />
            }
        })
    };

    view! {
        <div class="can-head">{head} {look}</div>
        {found}
    }
}
