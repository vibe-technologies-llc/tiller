use leptos::prelude::*;
use tiller_client::{Action, Bisect, ByHand, ByHandDeed, Topic};
use tiller_protocol::objects::MANUAL_PROBE;

#[cfg(debug_assertions)]
use crate::parts::button::Button;
use crate::{
    controls::ActionButton,
    link::{Feed, Link, expect_link},
    parts::{button::Look, card::Card},
};

const LOWER_STEPS: [f64; 4] = [-1.0, -0.1, -0.05, -0.01];
const RAISE_STEPS: [f64; 4] = [0.01, 0.05, 0.1, 1.0];

pub fn follow_by_hand(link: Link) -> Memo<ByHand> {
    let from_probe = link.follow(Feed::Object(MANUAL_PROBE.to_owned()), ByHand::of);
    let from_printer = link.follow(Feed::Printer, ByHand::of);
    let from_mesh = link.follow(Feed::Topic(Topic::Mesh), ByHand::of);

    Memo::new(move |_| {
        from_probe.with(|_| ());
        from_printer.with(|_| ());
        from_mesh.with(|_| ());
        link.read(ByHand::of)
    })
}

#[component]
pub fn ByHandCard() -> impl IntoView {
    let link = expect_link();
    let shown = follow_by_hand(link);
    let is_active = Memo::new(move |_| shown.read().is_active);

    view! {
        <Show when=move || is_active.get()>
            <Card title=ByHand::TITLE>
                <LiveByHand shown />
            </Card>
        </Show>
    }
}

#[component]
fn LiveByHand(shown: Memo<ByHand>) -> impl IntoView {
    let is_old = Memo::new(move |_| shown.read().is_old);
    let shared_refusal = Memo::new(move |_| shown.read().shared_refusal.clone());
    let point = Memo::new(move |_| shown.read().point.map(tiller_client::MeshPoint::words));
    let height = Memo::new(move |_| shown.read().height.clone());
    let lower = Memo::new(move |_| shown.read().lower.clone().unwrap_or_else(|| "–".to_owned()));
    let upper = Memo::new(move |_| shown.read().upper.clone().unwrap_or_else(|| "–".to_owned()));
    let bisect_down_spoken = Signal::derive(move || Some(shown.read().bisect_down.spoken.clone()));
    let bisect_up_spoken = Signal::derive(move || Some(shown.read().bisect_up.spoken.clone()));

    let lower_buttons = LOWER_STEPS
        .into_iter()
        .map(|millimetres| {
            let label = step_label(millimetres);
            let spoken = format!("Lower nozzle by {}", step_size(millimetres));

            view! {
                <ActionButton
                    action=Action::ByHand(ByHandDeed::Move { millimetres })
                    label
                    spoken=Some(spoken)
                />
            }
        })
        .collect_view();
    let raise_buttons = RAISE_STEPS
        .into_iter()
        .map(|millimetres| {
            let label = step_label(millimetres);
            let spoken = format!("Raise nozzle by {}", step_size(millimetres));

            view! {
                <ActionButton
                    action=Action::ByHand(ByHandDeed::Move { millimetres })
                    label
                    spoken=Some(spoken)
                />
            }
        })
        .collect_view();

    view! {
        <div class="by-hand" data-old=is_old>
            {move || {
                shared_refusal
                    .get()
                    .map(|reason| view! { <p class="quiet" role="status">{reason}</p> })
            }}
            {move || {
                point
                    .get()
                    .map(|words| view! { <p class="by-hand-point" role="status">{words}</p> })
            }}
            <div class="by-hand-heights">
                <div class="by-hand-bound">
                    <span class="by-hand-label">{ByHand::BELOW_LABEL}</span>
                    <span class="number">{lower}</span>
                </div>
                <div class="by-hand-current">
                    <span class="by-hand-label">{ByHand::CURRENT_LABEL}</span>
                    <span class="number by-hand-height" role="status">
                        {height}
                    </span>
                </div>
                <div class="by-hand-bound">
                    <span class="by-hand-label">{ByHand::ABOVE_LABEL}</span>
                    <span class="number">{upper}</span>
                </div>
            </div>
            <p class="quiet">{ByHand::GUIDE}</p>
            <div class="by-hand-steps">
                <div class="by-hand-group" role="group" aria-label=ByHand::LOWER_LABEL>
                    <span class="by-hand-label">{ByHand::LOWER_LABEL}</span>
                    <div class="by-hand-row">{lower_buttons}</div>
                </div>
                <div class="by-hand-group" role="group" aria-label=ByHand::RAISE_LABEL>
                    <span class="by-hand-label">{ByHand::RAISE_LABEL}</span>
                    <div class="by-hand-row">{raise_buttons}</div>
                </div>
                <div class="by-hand-group" role="group" aria-label=ByHand::HALFWAY_LABEL>
                    <span class="by-hand-label">{ByHand::HALFWAY_LABEL}</span>
                    <div class="by-hand-row">
                        <ActionButton
                            action=Action::ByHand(ByHandDeed::Bisect(Bisect::DownHalf))
                            label=ByHandDeed::Bisect(Bisect::DownHalf).label()
                            spoken=bisect_down_spoken
                        />
                        <ActionButton
                            action=Action::ByHand(ByHandDeed::Bisect(Bisect::UpHalf))
                            label=ByHandDeed::Bisect(Bisect::UpHalf).label()
                            spoken=bisect_up_spoken
                        />
                    </div>
                </div>
            </div>
            <div class="cluster">
                <ActionButton
                    action=Action::ByHand(ByHandDeed::Accept)
                    label=ByHandDeed::Accept.label()
                    spoken=Some("Accept the current Z height".to_owned())
                    look=Look::Primary
                />
                <ActionButton
                    action=Action::ByHand(ByHandDeed::Abort)
                    label=ByHandDeed::Abort.label()
                    spoken=Some("Abort the manual Z probe".to_owned())
                />
            </div>
            <p class="quiet">{ByHand::AFTER_ACCEPT}</p>
        </div>
    }
}

#[cfg(debug_assertions)]
#[component]
pub fn ByHandSample(shown: ByHand) -> impl IntoView {
    let lower = shown.lower.unwrap_or_else(|| "–".to_owned());
    let upper = shown.upper.unwrap_or_else(|| "–".to_owned());
    let lower_buttons = shown
        .lower_steps
        .into_iter()
        .map(|button| {
            view! {
                <Button
                    label=button.label
                    spoken=Some(button.spoken)
                    refused=button.refusal
                    on_press=|| {}
                />
            }
        })
        .collect_view();
    let raise_buttons = shown
        .raise_steps
        .into_iter()
        .map(|button| {
            view! {
                <Button
                    label=button.label
                    spoken=Some(button.spoken)
                    refused=button.refusal
                    on_press=|| {}
                />
            }
        })
        .collect_view();

    view! {
        <div class="by-hand">
            {shown
                .shared_refusal
                .map(|reason| view! { <p class="quiet" role="status">{reason}</p> })}
            {shown
                .point
                .map(|point| view! { <p class="by-hand-point" role="status">{point.words()}</p> })}
            <div class="by-hand-heights">
                <div class="by-hand-bound">
                    <span class="by-hand-label">{ByHand::BELOW_LABEL}</span>
                    <span class="number">{lower}</span>
                </div>
                <div class="by-hand-current">
                    <span class="by-hand-label">{ByHand::CURRENT_LABEL}</span>
                    <span class="number by-hand-height" role="status">
                        {shown.height}
                    </span>
                </div>
                <div class="by-hand-bound">
                    <span class="by-hand-label">{ByHand::ABOVE_LABEL}</span>
                    <span class="number">{upper}</span>
                </div>
            </div>
            <p class="quiet">{ByHand::GUIDE}</p>
            <div class="by-hand-steps">
                <div class="by-hand-group" role="group" aria-label=ByHand::LOWER_LABEL>
                    <span class="by-hand-label">{ByHand::LOWER_LABEL}</span>
                    <div class="by-hand-row">{lower_buttons}</div>
                </div>
                <div class="by-hand-group" role="group" aria-label=ByHand::RAISE_LABEL>
                    <span class="by-hand-label">{ByHand::RAISE_LABEL}</span>
                    <div class="by-hand-row">{raise_buttons}</div>
                </div>
                <div class="by-hand-group" role="group" aria-label=ByHand::HALFWAY_LABEL>
                    <span class="by-hand-label">{ByHand::HALFWAY_LABEL}</span>
                    <div class="by-hand-row">
                        <Button
                            label=shown.bisect_down.label
                            spoken=Some(shown.bisect_down.spoken)
                            refused=shown.bisect_down.refusal
                            on_press=|| {}
                        />
                        <Button
                            label=shown.bisect_up.label
                            spoken=Some(shown.bisect_up.spoken)
                            refused=shown.bisect_up.refusal
                            on_press=|| {}
                        />
                    </div>
                </div>
            </div>
            <div class="cluster">
                <Button
                    label=shown.accept.label
                    spoken=Some(shown.accept.spoken)
                    look=Look::Primary
                    refused=shown.accept.refusal
                    on_press=|| {}
                />
                <Button
                    label=shown.abort.label
                    spoken=Some(shown.abort.spoken)
                    refused=shown.abort.refusal
                    on_press=|| {}
                />
            </div>
            <p class="quiet">{ByHand::AFTER_ACCEPT}</p>
        </div>
    }
}

fn step_label(millimetres: f64) -> String {
    let sign = if millimetres > 0.0 { "+" } else { "−" };
    let digits = format!("{:.2}", millimetres.abs());
    let short = digits.trim_end_matches('0').trim_end_matches('.');

    format!("{sign}{short}")
}

fn step_size(millimetres: f64) -> String {
    let digits = format!("{:.2}", millimetres.abs());
    let short = digits.trim_end_matches('0').trim_end_matches('.');

    format!("{short} mm")
}
