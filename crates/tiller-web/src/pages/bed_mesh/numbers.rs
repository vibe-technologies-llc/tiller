use leptos::prelude::*;
use tiller_client::{BedShape, MeshTable};

#[component]
pub fn NumbersTable(shape: Signal<BedShape>) -> impl IntoView {
    let table = move || {
        let MeshTable { columns, rows } = shape.with(MeshTable::of);

        let head = columns
            .into_iter()
            .map(|name| view! { <th scope="col">{name}</th> })
            .collect_view();
        let body = rows
            .into_iter()
            .map(|row| {
                let heights = row
                    .heights
                    .into_iter()
                    .map(|height| view! { <td>{height}</td> })
                    .collect_view();

                view! {
                    <tr>
                        <th scope="row">{row.name}</th>
                        {heights}
                    </tr>
                }
            })
            .collect_view();

        view! {
            <table class="bed-table number">
                <thead>
                    <tr>
                        <th>{MeshTable::CORNER}</th>
                        {head}
                    </tr>
                </thead>
                <tbody>{body}</tbody>
            </table>
        }
    };

    view! {
        <p class="quiet">{MeshTable::ABOUT}</p>
        <div class="bed-numbers" tabindex="0" role="region" aria-label="Heights of the bed">
            {table}
        </div>
    }
}
