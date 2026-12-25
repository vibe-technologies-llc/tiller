use std::{sync::Arc, time::Duration};

use gpui::{AsyncApp, Entity};
use tiller_client::{CameraPlace, LARGEST_PICTURE, ShownCamera, VideoHope};
use tiller_link::{Address, Broadcast, BroadcastKind, Errand, Fetch, Followed, Wanted, WebRtcCall};
use tiller_protocol::calls::webcams::Signalling;

use super::{Developing, PictureTrouble, Stage};
use crate::{
    connection::Connection,
    errand::{WayIn, way_in, way_in_for_a_call},
    raster::decoded,
};

const LARGEST_PIECE_OF_VIDEO: usize = 16 * 1024 * 1024;
const SILENCE: Duration = Duration::from_secs(10);

pub async fn follow(
    connection: &Entity<Connection>,
    place: &CameraPlace,
    kind: BroadcastKind,
    stage: Stage,
    cx: &mut AsyncApp,
) -> Result<Broadcast, PictureTrouble> {
    let decoder = cx.update(|cx| Arc::clone(cx.image_decoder()));
    let WayIn {
        address,
        vouching,
        path,
        pass,
    } = way_to(connection, place, place.address().to_owned(), cx).await?;

    let followed = Followed {
        address,
        vouching,
        path,
        pass,
        kind,
        largest: match kind {
            BroadcastKind::Pictures => LARGEST_PICTURE,
            BroadcastKind::Video => LARGEST_PIECE_OF_VIDEO,
        },
        first_within: VideoHope::MOVES_WITHIN,
        silence: SILENCE,
    };

    Ok(Broadcast::follow(
        followed,
        Developing::new(stage, decoder),
    )?)
}

pub fn call(
    connection: &Entity<Connection>,
    place: &CameraPlace,
    signalling: Signalling,
    stage: Stage,
    cx: &mut AsyncApp,
) -> Result<Broadcast, PictureTrouble> {
    let decoder = cx.update(|cx| Arc::clone(cx.image_decoder()));
    let asked = place.address().to_owned();
    let (way, tokens) = match place {
        CameraPlace::AtTheServer(_) => way_in_for_a_call(connection, asked, cx),
        CameraPlace::Elsewhere(_) => (way_elsewhere(connection, &asked, cx)?, None),
    };

    let call = WebRtcCall {
        pass: way.pass,
        tokens,
        #[cfg(test)]
        connects_within: Duration::from_millis(400),
        ..WebRtcCall::new(way.address, way.vouching, way.path, signalling)
    };

    Ok(Broadcast::call(call, Developing::new(stage, decoder))?)
}

pub async fn take_a_still(
    connection: &Entity<Connection>,
    place: &CameraPlace,
    count: u64,
    stage: Stage,
    cx: &mut AsyncApp,
) -> Result<(), PictureTrouble> {
    let decoder = cx.update(|cx| Arc::clone(cx.image_decoder()));
    let WayIn {
        address,
        vouching,
        path,
        pass,
    } = way_to(connection, place, place.asked_anew(count), cx).await?;

    let fetch = Fetch::start(Wanted {
        address,
        vouching,
        path,
        pass,
        largest: LARGEST_PICTURE,
        limit: ShownCamera::LONGEST_FOR_A_STILL,
        errand: Errand::Whole,
    })?;

    cx.background_executor()
        .spawn(async move {
            let bytes = fetch.finish().await?;
            let image = decoded(&bytes, &*decoder).ok_or(PictureTrouble::NoPicture)?;
            let _nobody_may_watch = stage.show_an_image(image);

            Ok(())
        })
        .await
}

async fn way_to(
    connection: &Entity<Connection>,
    place: &CameraPlace,
    asked: String,
    cx: &mut AsyncApp,
) -> Result<WayIn, PictureTrouble> {
    match place {
        CameraPlace::AtTheServer(_) => Ok(way_in(connection, asked, cx).await?),

        CameraPlace::Elsewhere(_) => way_elsewhere(connection, &asked, cx),
    }
}

fn way_elsewhere(
    connection: &Entity<Connection>,
    asked: &str,
    cx: &mut AsyncApp,
) -> Result<WayIn, PictureTrouble> {
    let (address, path) = Address::of_a_camera(asked)?;

    let vouching = connection.read_with(cx, |connection, _| connection.vouching());

    Ok(WayIn {
        address,
        vouching,
        path,
        pass: None,
    })
}
