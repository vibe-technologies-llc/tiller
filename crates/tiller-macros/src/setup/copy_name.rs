use crate::klipper_config::WholeConfig;

pub fn name_of_the_copy(
    config: &WholeConfig,
    path: &str,
    moment: &str,
    is_taken: impl Fn(&str) -> bool,
) -> String {
    let (folder, name) = path
        .rfind('/')
        .map_or(("", path), |slash| path.split_at(slash + 1));
    let (stem, extension) = name
        .rfind('.')
        .filter(|dot| *dot > 0)
        .map_or((name, ""), |dot| name.split_at(dot));

    let as_klipper_names_them =
        |number: &str| format!("{folder}{stem}-{moment}{number}{extension}");
    let is_free = |copy: &String| !config.includes(copy) && !is_taken(copy);

    let numbers = std::iter::once(String::new()).chain((2..100).map(|number| format!("-{number}")));

    numbers
        .flat_map(|number| {
            let usual = as_klipper_names_them(&number);

            [
                usual.clone(),
                format!("{usual}.old"),
                format!("{folder}.old-{stem}-{moment}{number}{extension}"),
            ]
        })
        .find(is_free)
        .unwrap_or_else(|| as_klipper_names_them("-100"))
}
