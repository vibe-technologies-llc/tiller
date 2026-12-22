use tiller_protocol::{
    StatusTree,
    objects::{self, ExcludeObject},
};

#[derive(Clone, Debug, PartialEq)]
pub struct PrintedObject {
    pub name: String,
    pub center: Option<[f64; 2]>,
    pub outline: Vec<[f64; 2]>,
    pub is_excluded: bool,
    pub is_current: bool,
}

impl PrintedObject {
    pub(super) fn all(status: &StatusTree) -> Vec<Self> {
        let known: ExcludeObject = status.read(objects::EXCLUDE_OBJECT).unwrap_or_default();

        known
            .objects
            .into_iter()
            .map(|object| Self {
                is_excluded: known.excluded_objects.contains(&object.name),
                is_current: known.current_object.as_ref() == Some(&object.name),
                center: object.center.as_deref().and_then(point),
                outline: object
                    .polygon
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|corner| point(corner))
                    .collect(),
                name: object.name,
            })
            .collect()
    }
}

fn point(coordinates: &[f64]) -> Option<[f64; 2]> {
    coordinates.first_chunk().copied()
}
