use std::{
    collections::HashMap,
    env, fs,
    io::BufWriter,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::Duration,
};

use gpui::{
    BgraImage, Bounds, Context, Entity, IntoElement, Modifiers, MouseButton, Pixels, Point, Render,
    TestAppContext, VisualTestContext, Window, div, prelude::*, px, size,
};
use gpui_platform::{current_headless_renderer, current_text_system};
use tiller_theme::{Theme, built_in};

use super::Showcase;
use crate::{
    assets::Assets,
    ui::{
        fonts::SANS,
        overlays::Overlays,
        prepare,
        skin::{Skin, wear},
    },
};

const FOLDER: &str = "TILLER_LAB_FOLDER";
const THEMES: &str = "TILLER_LAB_THEMES";
const SIZES: &str = "TILLER_LAB_SIZES";
const PARTS: &str = "TILLER_LAB_PARTS";

const A_FIXED_MOMENT: Duration = Duration::from_hours(490_908);
const TALLEST: f32 = 4000.0;
const MARGIN: f32 = 16.0;
const BYTES_A_PIXEL: usize = 4;

const WIDTHS: [(&str, f32); 2] = [("wide", 520.0), ("phone", 358.0)];

const SCENES: [Scene; 7] = [
    Scene::of("dialog-and-toast", "dialog", "Open a dialog"),
    Scene::of("dialog-and-toast", "refusal", "Refuse something"),
    Scene::of("dialog-and-toast", "news", "Tell some news"),
    Scene::of("choices", "menu", "File"),
    Scene::holding("buttons", "held", "With an icon"),
    Scene::holding("buttons", "held-bare", "Bare"),
    Scene::holding("empty-state", "held-primary", "Upload"),
];

struct Scene {
    part: &'static str,
    name: &'static str,
    pressed: &'static str,
    is_let_go: bool,
}

struct Stage {
    showcase: Entity<Showcase>,
    overlays: Entity<Overlays>,
    part: usize,
    width: Pixels,
    titles: Vec<String>,
}

struct Wanted {
    folder: PathBuf,
    themes: Vec<Theme>,
    widths: Vec<(&'static str, f32)>,
    parts: Vec<String>,
}

impl Scene {
    const fn of(part: &'static str, name: &'static str, pressed: &'static str) -> Self {
        Self {
            part,
            name,
            pressed,
            is_let_go: true,
        }
    }

    const fn holding(part: &'static str, name: &'static str, held: &'static str) -> Self {
        Self {
            is_let_go: false,
            ..Self::of(part, name, held)
        }
    }
}

impl Stage {
    fn new(width: Pixels, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let overlays = cx.new(|_| Overlays::new());
        let showcase =
            cx.new(|cx| Showcase::new(None, overlays.clone(), || A_FIXED_MOMENT, window, cx));

        cx.observe(&showcase, |_, _, cx| cx.notify()).detach();
        cx.observe(&overlays, |_, _, cx| cx.notify()).detach();

        Self {
            showcase,
            overlays,
            part: 0,
            width,
            titles: Vec::new(),
        }
    }
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let cards = self
            .showcase
            .update(cx, |showcase, cx| showcase.cards(window, cx));

        self.titles = cards
            .iter()
            .flatten()
            .map(|card| card.title().to_owned())
            .collect();

        let card = cards.into_iter().flatten().nth(self.part);
        let dialog = self.overlays.update(cx, |overlays, cx| {
            overlays.dialog(cx).map(IntoElement::into_any_element)
        });

        div()
            .relative()
            .size_full()
            .bg(skin.ground)
            .text_color(skin.text)
            .font_family(SANS)
            .text_size(px(14.0))
            .line_height(px(21.0))
            .child(
                div()
                    .absolute()
                    .top(px(MARGIN))
                    .left(px(MARGIN))
                    .w(self.width)
                    .child(div().id(("part", self.part)).children(card)),
            )
            .children(dialog)
            .child(self.overlays.clone())
    }
}

impl Wanted {
    fn from_the_environment() -> Self {
        let listed = |name| {
            env::var(name)
                .unwrap_or_default()
                .split(',')
                .filter(|word| !word.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let folder = env::var_os(FOLDER).map_or_else(
            || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dist/lab/now"),
            PathBuf::from,
        );
        let (themes, sizes) = (listed(THEMES), listed(SIZES));

        Self {
            folder: folder.join("desktop"),
            themes: themes
                .iter()
                .map(|name| built_in(name).unwrap_or_else(|| panic!("no theme is called {name}")))
                .collect(),
            widths: WIDTHS
                .into_iter()
                .filter(|(name, _)| sizes.iter().any(|size| size == name))
                .collect(),
            parts: listed(PARTS),
        }
    }

    fn has(&self, slug: &str) -> bool {
        self.parts.is_empty() || self.parts.iter().any(|part| slug.contains(part))
    }
}

fn slugs(titles: &[String]) -> Vec<String> {
    let mut seen = HashMap::<String, usize>::new();

    titles
        .iter()
        .map(|title| {
            let slug = title
                .to_lowercase()
                .split(|letter: char| !letter.is_ascii_alphanumeric())
                .filter(|word| !word.is_empty())
                .collect::<Vec<_>>()
                .join("-");
            let count = seen.entry(slug.clone()).or_default();

            *count += 1;

            if *count == 1 {
                slug
            } else {
                format!("{slug}-{count}")
            }
        })
        .collect()
}

fn open_a_stage(theme: &Theme, width: f32) -> (Entity<Stage>, VisualTestContext) {
    let mut cx = TestAppContext::builder()
        .with_assets(Arc::new(Assets))
        .with_text_system(current_text_system())
        .with_renderer_factory(current_headless_renderer)
        .build();

    cx.update(|cx| {
        prepare(cx);
        wear(theme, cx);
    });

    let (stage, window) = cx.add_window_view(|window, cx| Stage::new(px(width), window, cx));

    window.simulate_resize(size(px(width + 2.0 * MARGIN), px(TALLEST)));
    window.run_until_parked_with_frame();
    (stage, window)
}

fn settle(window: &mut VisualTestContext) {
    for _ in 0..3 {
        window.update(|window, _| window.refresh());
        window.run_until_parked_with_frame();
    }
}

fn bounds_of(selector: &str, window: &mut VisualTestContext) -> Bounds<Pixels> {
    window
        .update(|window, _| window.debug_bounds(selector))
        .unwrap_or_else(|| panic!("nothing is drawn as {selector:?}"))
}

fn draw(window: &mut VisualTestContext) -> (BgraImage, f32) {
    window.update(|window, _| (window.render_to_image().unwrap(), window.scale_factor()))
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn write_down(path: &Path, picture: &BgraImage, cut: Bounds<Pixels>, scale: f32) {
    let whole = picture.size();
    let place = |length: Pixels| (f32::from(length) * scale).round().max(0.0) as usize;
    let (whole_width, whole_height) = (
        usize::try_from(whole.width.0).unwrap(),
        usize::try_from(whole.height.0).unwrap(),
    );

    let (left, right) = (place(cut.left()), place(cut.right()).min(whole_width));
    let (top, bottom) = (place(cut.top()), place(cut.bottom()).min(whole_height));

    let colours = picture
        .pixels()
        .chunks_exact(whole_width)
        .take(bottom)
        .skip(top)
        .flat_map(|row| &row[left..right])
        .flat_map(|&[blue, green, red, alpha]| [red, green, blue, alpha])
        .collect::<Vec<_>>();

    assert_eq!(
        colours.len(),
        (right - left) * (bottom - top) * BYTES_A_PIXEL
    );

    let file = BufWriter::new(fs::File::create(path).unwrap());
    let mut encoder = png::Encoder::new(
        file,
        u32::try_from(right - left).unwrap(),
        u32::try_from(bottom - top).unwrap(),
    );

    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&colours)
        .unwrap();
}

fn show_the_part(part: usize, stage: &Entity<Stage>, window: &mut VisualTestContext) {
    stage.update(window, |stage, cx| {
        stage.part = part;
        cx.notify();
    });
    settle(window);
}

fn draw_the_parts(wanted: &Wanted, theme: &Theme, (size_name, width): (&str, f32)) {
    let folder = wanted
        .folder
        .join(format!("{}-{size_name}", theme.name.to_lowercase()));
    let (stage, mut window) = open_a_stage(theme, width);

    let titles = window.read(|cx| stage.read(cx).titles.clone());

    fs::create_dir_all(&folder).unwrap();

    for (part, (title, slug)) in titles.iter().zip(slugs(&titles)).enumerate() {
        if !wanted.has(&slug) {
            continue;
        }

        show_the_part(part, &stage, &mut window);

        let card = bounds_of(&format!("card {title}"), &mut window);
        let (picture, scale) = draw(&mut window);

        assert!(
            card.bottom() < px(TALLEST),
            "{title} is taller than the stage"
        );

        write_down(&folder.join(format!("{slug}.png")), &picture, card, scale);

        for scene in SCENES.iter().filter(|scene| scene.part == slug) {
            draw_a_scene(&folder, theme, width, part, scene);
        }
    }
}

fn draw_a_scene(folder: &Path, theme: &Theme, width: f32, part: usize, scene: &Scene) {
    let (stage, mut window) = open_a_stage(theme, width);

    window.simulate_resize(size(px(width + 2.0 * MARGIN), px(844.0)));
    show_the_part(part, &stage, &mut window);

    let pressed = bounds_of(scene.pressed, &mut window).center();

    if scene.is_let_go {
        window.simulate_click(pressed, Modifiers::default());
    } else {
        window.simulate_mouse_down(pressed, MouseButton::Left, Modifiers::default());
    }

    settle(&mut window);

    let whole = window.update(|window, _| Bounds::new(Point::default(), window.viewport_size()));
    let (picture, scale) = draw(&mut window);
    let name = format!("{}--{}.png", scene.part, scene.name);

    write_down(&folder.join(name), &picture, whole, scale);
}

#[test]
#[ignore = "draws pictures for the skill ui-lab, which runs it"]
fn the_lab_draws_every_part() {
    let wanted = Wanted::from_the_environment();

    let wanted = &wanted;

    thread::scope(|scope| {
        for theme in &wanted.themes {
            for width in &wanted.widths {
                scope.spawn(move || draw_the_parts(wanted, theme, *width));
            }
        }
    });
}

#[test]
fn parts_of_the_same_title_get_names_of_their_own() {
    let titles = ["Spool", "Figures, bars and ranks", "Spool"].map(str::to_owned);

    assert_eq!(
        slugs(&titles),
        ["spool", "figures-bars-and-ranks", "spool-2"]
    );
}
