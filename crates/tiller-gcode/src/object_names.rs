use std::collections::HashSet;

const LONGEST_NAME: usize = 60;
const NAMELESS: &str = "object";

#[derive(Debug, Default)]
pub struct ObjectNames {
    taken: HashSet<String>,
}

impl ObjectNames {
    pub fn name_for(&mut self, label: &str) -> String {
        let name = plain(label);

        let numbered = (2..).map(|number| format!("{name}_{number}"));
        let mut free = [name.clone()]
            .into_iter()
            .chain(numbered)
            .filter(|name| self.taken.insert(name.to_uppercase()));

        free.next().expect("the numbers never run out")
    }
}

fn plain(label: &str) -> String {
    let words = label
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>();

    if words.is_empty() {
        NAMELESS.to_owned()
    } else {
        words.join("_").chars().take(LONGEST_NAME).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_one_word_klipper_reads_back() {
        let mut names = ObjectNames::default();

        for (label, name) in [
            ("cube_1.stl(1)", "cube_1_stl_1"),
            ("lid \"left\"; #2 id:0 copy 1", "lid_left_2_id_0_copy_1"),
            ("łódka='x'", "łódka_x"),
            ("../..", "object"),
        ] {
            assert_eq!(names.name_for(label), name);
        }
    }

    #[test]
    fn names_that_klipper_would_take_for_the_same_are_numbered() {
        let mut names = ObjectNames::default();

        let long = "a".repeat(200);

        assert_eq!(names.name_for("cube.stl"), "cube_stl");
        assert_eq!(names.name_for("Cube stl"), "Cube_stl_2");
        assert_eq!(names.name_for("cube-stl"), "cube_stl_3");
        assert_eq!(names.name_for("cube stl 2"), "cube_stl_2_2");
        assert_eq!(names.name_for(&long).len(), LONGEST_NAME);
    }
}
