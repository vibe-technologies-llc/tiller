use leptos::prelude::*;
use tiller_client::Page;

use crate::parts::{empty::Empty, icon::Icon};

#[component]
pub fn NotBuiltYet(page: Page, #[prop(optional)] children: Option<Children>) -> impl IntoView {
    view! {
        <h1>{page.title()}</h1>
        {children.map(|children| children())}
        <Empty icon=Icon::from(page) title=Page::NOT_BUILT_YET words=page.will_hold() />
    }
}
