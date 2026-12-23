use serde_json::{Value, json};
use tiller_protocol::{
    Call,
    calls::announcements::{
        AddFeed, AnnouncementId, AnnouncementList, AnnouncementsUpdated, DismissAnnouncement,
        FeedAction, FeedChange, Feeds, ListAnnouncements, ListFeeds, RemoveFeed,
        UpdateAnnouncements,
    },
};
use tiller_store::{KeyPath, Namespace, Store, StoreError};

use crate::{ApiError, App, Context, Registry, RegistryError, Route, params::NoParams};

const NAMESPACE: &str = "moonraker";
const STORED_FEEDS: &str = "announcements.stored_feeds";

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        ListAnnouncements::METHOD,
        Some(Route::get("/server/announcements/list")),
        list,
    )?;
    registry.add(
        UpdateAnnouncements::METHOD,
        Some(Route::post("/server/announcements/update")),
        update,
    )?;
    registry.add(
        DismissAnnouncement::METHOD,
        Some(Route::post("/server/announcements/dismiss")),
        dismiss,
    )?;
    registry.add(
        ListFeeds::METHOD,
        Some(Route::get("/server/announcements/feeds")),
        list_feeds,
    )?;
    registry.add(
        AddFeed::METHOD,
        Some(Route::post("/server/announcements/feed")),
        add_feed,
    )?;
    registry.add(
        RemoveFeed::METHOD,
        Some(Route::delete("/server/announcements/feed")),
        remove_feed,
    )
}

async fn list(context: Context, _asked: ListAnnouncements) -> Result<AnnouncementList, ApiError> {
    Ok(AnnouncementList {
        entries: Vec::new(),
        feeds: feeds_of(&context.app).await?,
    })
}

async fn update(
    context: Context,
    asked: UpdateAnnouncements,
) -> Result<AnnouncementsUpdated, ApiError> {
    let feeds = feeds_of(&context.app).await?;

    let unknown = asked
        .subscriptions
        .into_iter()
        .flatten()
        .find(|name| !feeds.contains(name));

    match unknown {
        Some(name) => Err(ApiError::FeedUnknown(name)),
        None => Err(ApiError::AnnouncementsNotFetched),
    }
}

async fn dismiss(
    _context: Context,
    dismissed: DismissAnnouncement,
) -> Result<AnnouncementId, ApiError> {
    Err(ApiError::AnnouncementMissing(dismissed.entry_id))
}

async fn list_feeds(context: Context, _params: NoParams) -> Result<Feeds, ApiError> {
    Ok(Feeds {
        feeds: feeds_of(&context.app).await?,
    })
}

async fn add_feed(context: Context, wanted: AddFeed) -> Result<FeedChange, ApiError> {
    let feed = wanted.name.to_lowercase();

    context
        .app
        .store()
        .write(move |store| {
            let mut feeds = stored_feeds(store)?;

            if feeds.contains(&feed) {
                return Ok(FeedChange {
                    feed,
                    action: FeedAction::Skipped,
                });
            }

            feeds.push(feed.clone());
            keep_feeds(store, &feeds)?;
            tracing::info!(feed, "a feed of announcements is kept, but none is fetched");

            Ok(FeedChange {
                feed,
                action: FeedAction::Added,
            })
        })
        .await
}

async fn remove_feed(context: Context, unwanted: RemoveFeed) -> Result<FeedChange, ApiError> {
    let feed = unwanted.name.to_lowercase();

    context
        .app
        .store()
        .write(move |store| {
            let mut feeds = stored_feeds(store)?;

            let before = feeds.len();

            feeds.retain(|known| *known != feed);

            if feeds.len() == before {
                return Err(ApiError::FeedNotStored(feed));
            }

            keep_feeds(store, &feeds)?;

            Ok(FeedChange {
                feed,
                action: FeedAction::Removed,
            })
        })
        .await
}

async fn feeds_of(app: &App) -> Result<Vec<String>, ApiError> {
    app.store().read(|store| Ok(stored_feeds(store)?)).await
}

fn stored_feeds(store: &Store) -> Result<Vec<String>, StoreError> {
    let stored = store.get(
        &Namespace::parse(NAMESPACE)?,
        &KeyPath::dotted(STORED_FEEDS)?,
    );

    match stored {
        Ok(Value::Array(feeds)) => Ok(feeds
            .into_iter()
            .filter_map(|feed| feed.as_str().map(str::to_owned))
            .collect()),

        Ok(_) | Err(StoreError::NamespaceMissing(_) | StoreError::KeyMissing { .. }) => {
            Ok(Vec::new())
        }

        Err(error) => Err(error),
    }
}

fn keep_feeds(store: &Store, feeds: &[String]) -> Result<(), StoreError> {
    store.insert(
        &Namespace::parse(NAMESPACE)?,
        &KeyPath::dotted(STORED_FEEDS)?,
        &json!(feeds),
    )
}
