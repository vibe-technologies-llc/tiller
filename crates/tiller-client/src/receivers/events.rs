use tiller_protocol::calls::notices::{NoticeEvent, NoticeReceiver, NoticeService};

pub(super) fn service_name(service: NoticeService) -> &'static str {
    match service {
        NoticeService::Ntfy => "ntfy",
        NoticeService::Webhook => "Webhook",
        NoticeService::Discord => "Discord",
        NoticeService::Telegram => "Telegram",
        NoticeService::Matrix => "Matrix",
        NoticeService::AppriseJson => "JSON (Apprise)",
    }
}

pub(super) fn event_name(event: NoticeEvent) -> &'static str {
    match event {
        NoticeEvent::Finished => "The print finished",
        NoticeEvent::Failed => "It failed",
        NoticeEvent::Cancelled => "Somebody cancelled it",
        NoticeEvent::Paused => "It paused",
        NoticeEvent::FirstLayer => "The first layer is done",
        NoticeEvent::Share => "A share of the print is done",
        NoticeEvent::Shutdown => "Klipper shut down",
        NoticeEvent::QueueWaits => "The job queue waits for you",
    }
}

fn in_a_few_words(event: NoticeEvent, shares: &[u8]) -> Option<String> {
    Some(match event {
        NoticeEvent::Finished => "finished".to_owned(),
        NoticeEvent::Failed => "failed".to_owned(),
        NoticeEvent::Cancelled => "cancelled".to_owned(),
        NoticeEvent::Paused => "paused".to_owned(),
        NoticeEvent::FirstLayer => "first layer".to_owned(),
        NoticeEvent::Shutdown => "shut down".to_owned(),
        NoticeEvent::QueueWaits => "queue waits".to_owned(),

        NoticeEvent::Share => {
            if shares.is_empty() {
                return None;
            }

            let shares: Vec<_> = shares.iter().map(|share| format!("{share} %")).collect();

            format!("at {}", shares.join(" and "))
        }
    })
}

pub(super) fn what_is_told(receiver: &NoticeReceiver) -> String {
    let events: Vec<_> = receiver
        .events
        .iter()
        .filter_map(|event| in_a_few_words(*event, &receiver.shares))
        .collect();
    let told = if events.is_empty() {
        "nothing".to_owned()
    } else {
        events.join(", ")
    };

    if receiver.quiet.enabled {
        format!(
            "{told}; quiet {} to {}",
            receiver.quiet.from, receiver.quiet.until
        )
    } else {
        told
    }
}

pub(super) fn where_it_leads(receiver: &NoticeReceiver) -> String {
    match &receiver.to {
        Some(to) => format!("{}, {to}", receiver.address),
        None => receiver.address.clone(),
    }
}
