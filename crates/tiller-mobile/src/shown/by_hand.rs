use tiller_client::{ByHand, HandButton, MeshPoint, format};

use crate::{ShownButton, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownHandButton {
    pub button: ShownButton,
    pub spoken: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownByHand {
    pub title: String,
    pub is_old: bool,
    pub height: String,
    pub lower: String,
    pub upper: String,
    pub below_label: String,
    pub current_label: String,
    pub above_label: String,
    pub point: Option<String>,
    pub guide: String,
    pub lower_label: String,
    pub lower_steps: Vec<ShownHandButton>,
    pub raise_label: String,
    pub raise_steps: Vec<ShownHandButton>,
    pub halfway_label: String,
    pub bisect_down: ShownHandButton,
    pub bisect_up: ShownHandButton,
    pub accept: ShownHandButton,
    pub abort: ShownHandButton,
    pub after_accept: String,
    pub shared_refusal: Option<String>,
    pub bar_summary: String,
    pub bar_open: String,
}

impl ShownByHand {
    pub(crate) fn of(view: &View) -> Option<Self> {
        let by_hand = ByHand::of(view.session);

        if !by_hand.is_active {
            return None;
        }

        let bar_summary = by_hand.bar_summary();
        let hand = |button: HandButton| ShownHandButton {
            spoken: button.spoken,
            button: ShownButton {
                label: button.label,
                refused: button.refusal,
                is_waiting: view.desk.is_waiting_for(&button.action),
                action: button.action.into(),
            },
        };

        Some(Self {
            title: ByHand::TITLE.to_owned(),
            is_old: by_hand.is_old,
            height: by_hand.height,
            lower: by_hand.lower.unwrap_or_else(|| format::UNKNOWN.to_owned()),
            upper: by_hand.upper.unwrap_or_else(|| format::UNKNOWN.to_owned()),
            below_label: ByHand::BELOW_LABEL.to_owned(),
            current_label: ByHand::CURRENT_LABEL.to_owned(),
            above_label: ByHand::ABOVE_LABEL.to_owned(),
            point: by_hand.point.map(MeshPoint::words),
            guide: ByHand::GUIDE.to_owned(),
            lower_label: ByHand::LOWER_LABEL.to_owned(),
            lower_steps: by_hand.lower_steps.into_iter().map(hand).collect(),
            raise_label: ByHand::RAISE_LABEL.to_owned(),
            raise_steps: by_hand.raise_steps.into_iter().map(hand).collect(),
            halfway_label: ByHand::HALFWAY_LABEL.to_owned(),
            bisect_down: hand(by_hand.bisect_down),
            bisect_up: hand(by_hand.bisect_up),
            accept: hand(by_hand.accept),
            abort: hand(by_hand.abort),
            after_accept: ByHand::AFTER_ACCEPT.to_owned(),
            shared_refusal: by_hand.shared_refusal,
            bar_summary,
            bar_open: ByHand::BAR_OPEN.to_owned(),
        })
    }
}
