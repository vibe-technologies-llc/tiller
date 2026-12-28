use std::{
    ffi::OsString,
    io::ErrorKind,
    os::fd::AsFd,
    process::{ExitStatus, Stdio},
    sync::Arc,
};

use bytes::Bytes;
use tiller_protocol::calls::{
    cameras::{Encoder, FrameSize},
    webcams::Rotation,
};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    process::{Child, ChildStdin},
    task::JoinHandle,
    time::timeout,
};

use crate::{
    Bounds, CameraError, Programs,
    arguments::{to_film, to_turn},
    child::{Outlet, Start, start},
    choice::usual_threads,
    jpeg,
    programs::FFMPEG,
    words::Words,
};

const LARGEST: (u32, u32) = (3840, 2160);
const LARGEST_OF_A_BOARD: (u32, u32) = (1920, 1080);
const SMALLEST_SIDE: u32 = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Turned {
    pub rotation: Rotation,
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
}

impl Turned {
    fn lies_on_its_side(self) -> bool {
        matches!(
            self.rotation,
            Rotation::Clockwise | Rotation::CounterClockwise
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Film {
    pub encoder: Encoder,
    pub device: Option<String>,
    pub size: FrameSize,
    pub turned: Turned,
    pub frame_rate: u32,
    pub coarseness: u32,
    pub threads: u32,
}

impl Film {
    pub fn of(
        first: &[u8],
        (encoder, device): (Encoder, Option<String>),
        turned: Turned,
        frame_rate: u32,
        coarseness: u32,
        cores: usize,
    ) -> Result<Self, CameraError> {
        let size = jpeg::size(first).ok_or(CameraError::NoSizeOfAFilm)?;
        let largest = if encoder == Encoder::V4l2 {
            LARGEST_OF_A_BOARD
        } else {
            LARGEST
        };

        Ok(Self {
            encoder,
            device,
            size: size_within(size, turned, largest).ok_or(CameraError::NoSizeOfAFilm)?,
            turned,
            frame_rate,
            coarseness,
            threads: usual_threads(cores),
        })
    }

    pub fn begin(&self, programs: &Programs, into: impl AsFd) -> Result<Filming, CameraError> {
        let outlet = Outlet::file(into.as_fd()).map_err(|source| CameraError::NotStarted {
            program: FFMPEG,
            source,
        })?;
        let arguments = to_film(self, outlet.address());

        Filming::with(programs, arguments, Stdio::null(), vec![outlet])
    }
}

fn size_within(
    (width, height): (u32, u32),
    turned: Turned,
    largest: (u32, u32),
) -> Option<FrameSize> {
    let (width, height) = if turned.lies_on_its_side() {
        (height, width)
    } else {
        (width, height)
    };

    if width == 0 || height == 0 {
        return None;
    }

    let (widest, highest) = (largest.0.min(width), largest.1.min(height));

    let (width, height) = if widest * height > highest * width {
        (highest * width / height, highest)
    } else {
        (widest, widest * height / width)
    };
    let even = |side: u32| (side & !1).max(SMALLEST_SIDE);

    FrameSize::new(even(width), even(height)).ok()
}

pub struct Filming {
    child: Child,
    pictures: Option<ChildStdin>,
    words: Arc<Words>,
    listening: JoinHandle<()>,
}

impl Drop for Filming {
    fn drop(&mut self) {
        self.listening.abort();
    }
}

impl Filming {
    fn with(
        programs: &Programs,
        arguments: Vec<OsString>,
        output: Stdio,
        outlets: Vec<Outlet>,
    ) -> Result<Self, CameraError> {
        let mut child = start(Start {
            name: FFMPEG,
            path: &programs.ffmpeg()?,
            priority: programs.priority(),
            arguments,
            input: Stdio::piped(),
            output,
            outlets,
        })?;

        let words = Arc::new(Words::default());
        let spoken = child.stderr.take();
        let heard = Arc::clone(&words);

        Ok(Self {
            pictures: child.stdin.take(),
            child,
            words,
            listening: tokio::spawn(async move {
                if let Some(spoken) = spoken {
                    heard.hear(spoken).await;
                }
            }),
        })
    }

    pub async fn add(&mut self, picture: &[u8], bounds: &Bounds) -> Result<(), CameraError> {
        let Some(pictures) = &mut self.pictures else {
            return Err(self.why(None));
        };

        match timeout(bounds.film_takes_a_picture, pictures.write_all(picture)).await {
            Ok(Ok(())) => Ok(()),
            Err(_) => Err(self.why(None)),

            Ok(Err(error)) if error.kind() == ErrorKind::BrokenPipe => {
                let status = timeout(bounds.farewell, self.child.wait()).await;

                Err(self
                    .why_after_the_last_word(status.ok().and_then(Result::ok), bounds)
                    .await)
            }

            Ok(Err(error)) => Err(CameraError::Unreadable(error)),
        }
    }

    pub async fn finish(mut self, bounds: &Bounds) -> Result<(), CameraError> {
        self.pictures = None;

        match timeout(bounds.film_is_finished, self.child.wait()).await {
            Ok(Ok(status)) if status.success() => Ok(()),
            Ok(Ok(status)) => Err(self.why_after_the_last_word(Some(status), bounds).await),
            Ok(Err(error)) => Err(CameraError::Unreadable(error)),
            Err(_) => Err(self.why(None)),
        }
    }

    async fn why_after_the_last_word(
        &mut self,
        status: Option<ExitStatus>,
        bounds: &Bounds,
    ) -> CameraError {
        let _is_over = timeout(bounds.farewell, &mut self.listening).await;

        self.why(status)
    }

    fn why(&self, status: Option<ExitStatus>) -> CameraError {
        CameraError::Ended(self.words.why_it_ended(FFMPEG, status))
    }
}

impl Programs {
    pub async fn turn(
        &self,
        picture: Bytes,
        turned: Turned,
        bounds: &Bounds,
    ) -> Result<Bytes, CameraError> {
        if turned == Turned::default() {
            return Ok(picture);
        }

        let mut turning = Filming::with(self, to_turn(turned), Stdio::piped(), Vec::new())?;
        let mut done = Vec::new();

        let most = u64::try_from(bounds.picture_bytes).unwrap_or(u64::MAX);
        let output = turning.child.stdout.take();
        let reading = async {
            if let Some(output) = output {
                let _ = output.take(most).read_to_end(&mut done).await;
            }
        };
        let writing = async {
            let given = turning.add(&picture, bounds).await;

            turning.pictures = None;
            given
        };

        let ((), given) = timeout(bounds.film_takes_a_picture, async {
            tokio::join!(reading, writing)
        })
        .await
        .map_err(|_| CameraError::Stuck)?;

        given?;
        turning.finish(bounds).await?;

        jpeg::whole(done.into()).ok_or(CameraError::NoPictureStream)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size_of(comes: (u32, u32), rotation: Rotation, largest: (u32, u32)) -> (u32, u32) {
        let turned = Turned {
            rotation,
            ..Turned::default()
        };
        let size = size_within(comes, turned, largest).unwrap();

        (size.width(), size.height())
    }

    #[test]
    fn a_film_is_as_large_as_its_pictures_and_no_larger_than_an_encoder_takes() {
        let upright = Rotation::Upright;

        assert_eq!(size_of((1280, 720), upright, LARGEST), (1280, 720));
        assert_eq!(size_of((641, 481), upright, LARGEST), (640, 480));
        assert_eq!(size_of((8000, 6000), upright, LARGEST), (2880, 2160));
        assert_eq!(
            size_of((2560, 1440), upright, LARGEST_OF_A_BOARD),
            (1920, 1080)
        );
        assert_eq!(
            size_of((1280, 720), Rotation::Clockwise, LARGEST),
            (720, 1280)
        );
        assert_eq!(size_within((0, 720), Turned::default(), LARGEST), None);
    }
}
