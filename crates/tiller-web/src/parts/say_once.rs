use leptos::{context::Provider, prelude::*};

use super::fresh_id;

#[derive(Clone)]
pub struct SaidAbove {
    id: String,
    reason: Signal<Option<String>>,
}

impl SaidAbove {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn covers(&self, refused: Option<&str>) -> bool {
        refused.is_some() && self.reason.read().as_deref() == refused
    }
}

#[component]
pub fn SayOnce(#[prop(into)] reason: Signal<Option<String>>, children: Children) -> impl IntoView {
    let id = fresh_id("reason");
    let said = SaidAbove {
        id: id.clone(),
        reason,
    };

    view! {
        <p class="field-problem" id=id>
            {reason}
        </p>
        <Provider value=said>{children()}</Provider>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_reason_said_above_is_covered_by_it() {
        let owner = Owner::new();

        owner.set();

        let reason = RwSignal::new(Some("Klipper has shut down".to_owned()));
        let said = SaidAbove {
            id: "reason-0".to_owned(),
            reason: reason.into(),
        };

        assert!(said.covers(Some("Klipper has shut down")));
        assert!(!said.covers(Some("Klipper controls this by itself")));
        assert!(!said.covers(None));

        reason.set(None);

        assert!(!said.covers(None));
        assert!(!said.covers(Some("Klipper has shut down")));
    }
}
