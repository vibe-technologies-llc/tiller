use leptos::prelude::*;

const JOINTS: [char; 3] = ['_', '-', '.'];

#[component]
pub fn LongName(#[prop(into)] name: Signal<String>) -> impl IntoView {
    move || {
        name.read()
            .split_inclusive(JOINTS)
            .map(|piece| {
                view! {
                    {piece.to_owned()}
                    <wbr />
                }
            })
            .collect_view()
    }
}

#[cfg(test)]
mod tests {
    use leptos::prelude::*;

    use super::LongName;

    #[test]
    fn a_long_name_may_break_behind_its_joints_and_loses_nothing() {
        let owner = Owner::new();

        let page = owner.with(|| view! { <LongName name="part_0.2mm-MK4.gcode" /> }.to_html());
        let pieces: Vec<_> = page
            .split("<wbr>")
            .map(|piece| piece.replace("<!>", ""))
            .collect();

        assert_eq!(pieces, ["part_", "0.", "2mm-", "MK4.", "gcode", ""]);
    }
}
