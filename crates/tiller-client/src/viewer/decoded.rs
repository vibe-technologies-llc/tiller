use tiller_gcode::{ToolpathDecoder, Toolpaths};

use super::{
    ViewerRoom,
    camera::Extent,
    inks::SpeedRanges,
    shell::{Shell, ShellMaker},
};

#[derive(Debug)]
pub struct Decoding {
    decoder: ToolpathDecoder,
    room: ViewerRoom,
}

#[derive(Debug)]
pub struct GettingReady {
    paths: Toolpaths,
    shell: ShellMaker,
    room: ViewerRoom,
}

#[derive(Debug)]
pub struct DecodedFile {
    pub(super) paths: Toolpaths,
    pub(super) shell: Shell,
    pub(super) extent: Extent,
    pub(super) speeds: SpeedRanges,
    pub(super) room: ViewerRoom,
}

impl Decoding {
    pub fn within(room: ViewerRoom) -> Self {
        Self {
            decoder: ToolpathDecoder::holding_at_most(room.for_toolpaths()),
            room,
        }
    }

    pub fn read(&mut self, piece: &[u8]) {
        self.decoder.read(piece);
    }

    pub fn bytes_read(&self) -> u64 {
        self.decoder.bytes_read()
    }

    pub fn finish(self) -> GettingReady {
        let paths = self.decoder.finish();

        GettingReady {
            shell: ShellMaker::of(&paths),
            paths,
            room: self.room,
        }
    }
}

impl GettingReady {
    pub fn go_on(&mut self) -> bool {
        self.shell.go_on(&self.paths)
    }

    pub fn finish(mut self) -> DecodedFile {
        while !self.go_on() {}

        DecodedFile {
            extent: Extent::of(&self.paths),
            speeds: SpeedRanges::of(self.paths.tally()),
            shell: self.shell.finish(),
            paths: self.paths,
            room: self.room,
        }
    }
}

impl DecodedFile {
    pub fn read_whole(bytes: &[u8], room: ViewerRoom) -> Self {
        let mut decoding = Decoding::within(room);

        decoding.read(bytes);
        decoding.finish().finish()
    }

    pub fn layers(&self) -> usize {
        self.paths.layers().len()
    }
}
