mod arcs;
mod decoder;
mod line_end;
mod line_kind;
mod piece;
mod tally;
mod thinning;

pub use self::{
    decoder::ToolpathDecoder,
    line_kind::LineKind,
    piece::{Piece, Step},
    tally::Tally,
    thinning::Simplified,
};
use crate::Bounds;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathLayer {
    pub height: f64,
    pub begins_at: u64,
    pub ends_at: u64,
    pub steps: u64,
    first_piece: usize,
    pieces: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathPlace {
    pub layer: usize,
    pub printed_to: u64,
    pub at: Option<[f64; 3]>,
}

#[derive(Debug, Default)]
pub struct Toolpaths {
    pieces: Vec<Piece>,
    layers: Vec<PathLayer>,
    bounds: Option<Bounds>,
    tally: Tally,
    simplified: Simplified,
    held: usize,
}

impl Toolpaths {
    pub fn layers(&self) -> &[PathLayer] {
        &self.layers
    }

    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }

    pub fn pieces(&self, layer: usize) -> &[Piece] {
        self.layers.get(layer).map_or(&[], |layer| {
            &self.pieces[layer.first_piece..layer.first_piece + layer.pieces]
        })
    }

    pub fn steps(&self, layer: usize) -> impl Iterator<Item = Step> {
        self.pieces(layer).iter().flat_map(Piece::steps)
    }

    pub fn bounds(&self) -> Option<Bounds> {
        self.bounds
    }

    pub fn tally(&self) -> &Tally {
        &self.tally
    }

    pub fn simplified(&self) -> Simplified {
        self.simplified
    }

    pub fn bytes_held(&self) -> usize {
        self.held
    }

    pub fn place_at(&self, position: u64) -> Option<PathPlace> {
        let begun = self
            .layers
            .partition_point(|layer| layer.begins_at < position);
        let layer = begun.saturating_sub(1);

        let pieces = self.pieces(layer);
        let reached = pieces.partition_point(|piece| piece.begins_at() < position);

        let last = pieces[..reached].iter().rev().take(2).find_map(|piece| {
            piece
                .steps()
                .take_while(|step| step.ends_at <= position)
                .last()
        });

        (!self.layers.is_empty()).then(|| PathPlace {
            layer,
            printed_to: last.map_or(0, |step| step.ends_at),
            at: last.map(|step| step.to),
        })
    }
}
