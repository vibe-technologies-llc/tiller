use std::ops::Range;

use tiller_gcode::{Canvas, Step, Stripe};

use super::{
    Hue, Printed, ViewerFace, ViewerScene,
    camera::{PaintedArea, Projection},
};

const WIDTH_OF_A_LINE: f64 = 0.42;
const THINNEST: f64 = 1.1;
const THIN: f64 = 0.8;
const THICKEST_THIN: f64 = 0.12;
const MOST_LAYERS_BELOW: usize = 24;
const SQUARES_OF_THE_BED: f64 = 50.0;
const NOZZLE: f64 = 5.0;
const RING_AROUND_IT: f64 = 2.0;
const SHORTEST: f32 = 0.7;
const DARKEST: f64 = 0.34;
const RIBS_AT_ONCE: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Work {
    Bed,
    Below { layer: usize, piece: usize },
    Solid { layer: usize, piece: usize },
    Ribs { from: usize },
    KeepTheGround,
    Shown { piece: usize },
    Moves { piece: usize },
    Nozzle,
}

#[derive(Clone, Copy, Debug)]
struct Lines {
    half: f32,
    thin: f32,
    shades: bool,
}

#[derive(Debug)]
pub struct Painting {
    scene: ViewerScene,
    seen: Projection,
    lines: Lines,
    canvas: Canvas,
    ground: Option<Canvas>,
    work: Vec<Work>,
    done: usize,
}

struct Trail {
    from: [f32; 2],
    to: [f32; 2],
    end: [f64; 3],
    half: f32,
    hue: Hue,
}

impl Painting {
    pub fn of(scene: ViewerScene, is_quick: bool, former: Option<Self>) -> Self {
        let size = scene.size();
        let ratio = scene.pixels_for_one;
        let area = PaintedArea {
            width: f64::from(size[0]),
            height: f64::from(size[1]),
        };
        let seen = scene.camera.projection(scene.file.extent, area);

        let ground = former
            .filter(|former| former.scene.has_the_ground_of(&scene))
            .and_then(|former| former.ground);

        let work = work_for(&scene, is_quick, ground.is_some());
        let canvas = ground
            .clone()
            .unwrap_or_else(|| Canvas::filled(size, scene.inks.paper.channels()));

        Self {
            lines: Lines {
                half: half_of((WIDTH_OF_A_LINE * seen.scale).max(THINNEST * ratio)),
                thin: half_of((THICKEST_THIN * seen.scale).max(THIN * ratio)),
                shades: scene.camera.face == ViewerFace::InSpace,
            },
            scene,
            seen,
            canvas,
            ground,
            work,
            done: 0,
        }
    }

    pub fn go_on(&mut self) -> bool {
        let Some(work) = self.work.get(self.done).copied() else {
            return true;
        };

        self.done += 1;

        match work {
            Work::Bed => self.paint_the_bed(),
            Work::Below { layer, piece } => self.paint_below(layer, piece),
            Work::Solid { layer, piece } => self.paint_piece(layer, piece, Printed::Whole),
            Work::Ribs { from } => self.paint_ribs(from),
            Work::KeepTheGround => self.ground = Some(self.canvas.clone()),
            Work::Shown { piece } => self.paint_piece(self.scene.layer, piece, self.scene.printed),
            Work::Moves { piece } => self.paint_moves(piece),
            Work::Nozzle => self.paint_the_nozzle(),
        }

        self.done == self.work.len()
    }

    #[must_use]
    pub fn finish(mut self) -> Self {
        while !self.go_on() {}

        self
    }

    pub fn size(&self) -> [u32; 2] {
        self.scene.size()
    }

    pub fn pixels(&self) -> &[u8] {
        self.canvas.pixels()
    }

    pub fn pixels_blue_first(&self) -> Vec<u8> {
        let mut pixels = self.pixels().to_vec();

        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }

        pixels
    }

    pub fn scene(&self) -> &ViewerScene {
        &self.scene
    }

    fn paint_the_bed(&mut self) {
        let Some([[left, front], [right, back]]) = self.scene.bed else {
            return;
        };

        let half = half_of(self.scene.pixels_for_one);
        let across = lines_between(left, right).map(|x| [[x, front], [x, back]]);
        let along = lines_between(front, back).map(|y| [[left, y], [right, y]]);

        let lines: Vec<_> = across.chain(along).collect();

        for [from, to] in lines {
            let [from, to] = [from, to].map(|[x, y]| self.seen.place([x, y, 0.0]));

            self.canvas
                .paint(Stripe { from, to, half }, self.scene.inks.bed.channels());
        }
    }

    fn paint_below(&mut self, layer: usize, piece: usize) {
        let hue = self.scene.inks.below;
        let half = self.lines.half;

        self.paint_steps(layer, piece, |step| step.prints.then_some((hue, half)));
    }

    fn paint_piece(&mut self, layer: usize, piece: usize, printed: Printed) {
        let (colouring, alone) = (self.scene.colouring, self.scene.alone);
        let (speeds, faint) = (self.scene.file.speeds, self.scene.inks.below);
        let Lines { half, thin, shades } = self.lines;

        self.paint_steps(layer, piece, |step| {
            if !step.prints {
                return None;
            }

            let is_printed = match printed {
                Printed::Whole => true,
                Printed::UpTo(place) => step.ends_at <= place,
                Printed::Nothing => false,
            };
            let half = if is_printed { half } else { thin };

            let key = colouring.key(step, speeds);
            let hue = if alone.is_none_or(|alone| alone == key) {
                key.hue()
            } else {
                faint
            };

            Some((if shades { shaded(hue, step) } else { hue }, half))
        });
    }

    fn paint_moves(&mut self, piece: usize) {
        let hue = self.scene.inks.moves;
        let half = half_of(self.scene.pixels_for_one);

        self.paint_steps(self.scene.layer, piece, |step| {
            (!step.prints).then_some((hue, half))
        });
    }

    fn paint_steps(
        &mut self,
        layer: usize,
        piece: usize,
        look: impl Fn(&Step) -> Option<(Hue, f32)>,
    ) {
        let Some(piece) = self.scene.file.paths.pieces(layer).get(piece) else {
            return;
        };
        let canvas = &mut self.canvas;
        let mut trail: Option<Trail> = None;

        for step in piece.steps() {
            let Some((hue, half)) = look(&step) else {
                Trail::end(trail.take().as_ref(), canvas);
                continue;
            };
            let to = self.seen.place(step.to);

            trail = Some(match trail.take() {
                #[allow(clippy::float_cmp)]
                Some(trail) if trail.goes_on(&step, hue, half) => Trail {
                    to,
                    end: step.to,
                    ..trail
                },

                former => {
                    let follows = former
                        .as_ref()
                        .filter(|former| former.touches(&step))
                        .map(|former| former.to);

                    Trail::end(former.as_ref(), canvas);

                    Trail {
                        from: follows.unwrap_or_else(|| self.seen.place(step.from)),
                        to,
                        end: step.to,
                        half,
                        hue,
                    }
                }
            });
        }

        Trail::end(trail.as_ref(), canvas);
    }

    fn paint_ribs(&mut self, from: usize) {
        let file = &self.scene.file;
        let ribs = file.shell.up_to(self.scene.layer);
        let ribs = &ribs[from.min(ribs.len())..(from + RIBS_AT_ONCE).min(ribs.len())];

        let gap = file.shell.gap() * self.seen.upright;
        let half = half_of(gap.max(WIDTH_OF_A_LINE * self.seen.scale)).max(self.lines.half);

        for rib in ribs {
            let key = self.scene.colouring.key(&rib.look, file.speeds);
            let hue = if self.scene.alone.is_none_or(|alone| alone == key) {
                key.hue()
            } else {
                self.scene.inks.below
            };

            for ends in rib.corners.windows(2) {
                let step = Step {
                    from: ends[0],
                    to: ends[1],
                    ..rib.look
                };

                self.canvas.paint(
                    Stripe {
                        from: self.seen.place(step.from),
                        to: self.seen.place(step.to),
                        half,
                    },
                    shaded(hue, &step).channels(),
                );
            }
        }
    }

    fn paint_the_nozzle(&mut self) {
        let Some(nozzle) = self.scene.nozzle else {
            return;
        };
        let at = self.seen.place(nozzle);
        let ratio = self.scene.pixels_for_one;

        for (half, hue) in [
            (NOZZLE + RING_AROUND_IT, self.scene.inks.paper),
            (NOZZLE, self.scene.inks.nozzle),
        ] {
            self.canvas.paint(
                Stripe {
                    from: at,
                    to: at,
                    half: half_of(half * 2.0 * ratio),
                },
                hue.channels(),
            );
        }
    }
}

impl Trail {
    fn end(trail: Option<&Self>, canvas: &mut Canvas) {
        if let Some(&Self {
            from,
            to,
            half,
            hue,
            ..
        }) = trail
        {
            canvas.paint(Stripe { from, to, half }, hue.channels());
        }
    }

    #[allow(clippy::float_cmp)]
    fn touches(&self, step: &Step) -> bool {
        self.end == step.from
    }

    #[allow(clippy::float_cmp)]
    fn goes_on(&self, step: &Step, hue: Hue, half: f32) -> bool {
        let length = (self.to[0] - self.from[0]).hypot(self.to[1] - self.from[1]);

        length < SHORTEST && self.hue == hue && self.half == half && self.touches(step)
    }
}

fn work_for(scene: &ViewerScene, is_quick: bool, has_the_ground: bool) -> Vec<Work> {
    let paths = &scene.file.paths;
    let layer = scene.layer;
    let pieces = |layer: usize| 0..paths.pieces(layer).len();

    let mut work = Vec::new();

    if !has_the_ground {
        work.push(Work::Bed);

        match (scene.camera.face, is_quick) {
            (ViewerFace::FromAbove, true) => {}

            (ViewerFace::FromAbove, false) => {
                for layer in layers_below(scene) {
                    work.extend(pieces(layer).map(|piece| Work::Below { layer, piece }));
                }
            }

            (ViewerFace::InSpace, true) => work.extend(
                (0..scene.file.shell.up_to(layer).len())
                    .step_by(RIBS_AT_ONCE)
                    .map(|from| Work::Ribs { from }),
            ),

            (ViewerFace::InSpace, false) => {
                for layer in by_height(scene, 0..layer) {
                    work.extend(pieces(layer).map(|piece| Work::Solid { layer, piece }));
                }
            }
        }

        if !is_quick {
            work.push(Work::KeepTheGround);
        }
    }

    work.extend(pieces(layer).map(|piece| Work::Shown { piece }));

    if scene.shows_moves {
        work.extend(pieces(layer).map(|piece| Work::Moves { piece }));
    }

    work.push(Work::Nozzle);
    work
}

fn layers_below(scene: &ViewerScene) -> Vec<usize> {
    let mut room = scene.file.room.for_the_layers_below();
    let lowest = scene.layer.saturating_sub(MOST_LAYERS_BELOW);

    let mut layers: Vec<_> = by_height(scene, lowest..scene.layer)
        .into_iter()
        .rev()
        .take_while(|layer| {
            let bytes: usize = scene
                .file
                .paths
                .pieces(*layer)
                .iter()
                .map(tiller_gcode::Piece::bytes)
                .sum();

            let fits = bytes <= room;

            room = room.saturating_sub(bytes);
            fits
        })
        .collect();

    layers.reverse();
    layers
}

fn by_height(scene: &ViewerScene, layers: Range<usize>) -> Vec<usize> {
    let all = scene.file.paths.layers();
    let mut layers: Vec<_> = layers.collect();

    layers.sort_by(|one, other| all[*one].height.total_cmp(&all[*other].height));
    layers
}

fn shaded(hue: Hue, step: &Step) -> Hue {
    let [across, along] = [step.to[0] - step.from[0], step.to[1] - step.from[1]];

    let length = across.hypot(along);

    if length <= 0.0 {
        return hue;
    }

    let faces_the_light = (across.mul_add(0.8, along * -0.6) / length).abs();

    hue.towards(Hue(0), DARKEST * (1.0 - faces_the_light))
}

#[allow(clippy::cast_possible_truncation)]
fn half_of(width: f64) -> f32 {
    (width / 2.0) as f32
}

fn lines_between(from: f64, to: f64) -> impl Iterator<Item = f64> {
    let first = (from / SQUARES_OF_THE_BED).floor() * SQUARES_OF_THE_BED + SQUARES_OF_THE_BED;
    let inside = std::iter::successors(Some(first), |line| Some(line + SQUARES_OF_THE_BED))
        .take_while(move |line| *line < to - 1.0)
        .take(200);

    [from].into_iter().chain(inside).chain([to])
}
