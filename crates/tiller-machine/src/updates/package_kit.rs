use std::{collections::BTreeSet, time::Duration};

use futures_util::StreamExt as _;
use tokio::time::timeout;
use zbus::{
    Connection, MatchRule, MessageStream, OwnedObjectPath, connection::Builder, message::Type,
    names::MemberName, proxy,
};

use super::{ToolError, words::line};

const LONGEST_ANSWER: Duration = Duration::from_secs(20);
const TRANSACTION: &str = "org.freedesktop.PackageKit.Transaction";
const NO_FILTER: u64 = 1 << 1;
const DONE: u32 = 1;
const MOST_PACKAGES: usize = 20_000;
const LONGEST_REASON: usize = 400;
const HINTS: [&str; 3] = [
    "interactive=false",
    "background=true",
    "cache-age=4294967295",
];

#[proxy(
    interface = "org.freedesktop.PackageKit",
    default_service = "org.freedesktop.PackageKit",
    default_path = "/org/freedesktop/PackageKit"
)]
trait Manager {
    fn create_transaction(&self) -> zbus::Result<OwnedObjectPath>;
}

#[proxy(
    interface = "org.freedesktop.PackageKit.Transaction",
    default_service = "org.freedesktop.PackageKit"
)]
trait Transaction {
    fn set_hints(&self, hints: &[&str]) -> zbus::Result<()>;

    fn get_updates(&self, filter: u64) -> zbus::Result<()>;
}

#[derive(Clone, Debug)]
pub enum PackageKit {
    Nowhere,
    OnTheSystemBus,
    Over(Connection),
}

impl PackageKit {
    pub(super) async fn waiting(&self, within: Duration) -> Result<Vec<String>, ToolError> {
        let connection = match self {
            Self::Nowhere => return Err(ToolError::NoPackages(None)),
            Self::Over(connection) => connection.clone(),
            Self::OnTheSystemBus => Builder::system()
                .method_timeout(LONGEST_ANSWER)
                .build()
                .await
                .map_err(|error| ToolError::NoPackages(Some(error)))?,
        };

        timeout(within, ask(&connection))
            .await
            .map_err(|_| ToolError::TookTooLong {
                program: "PackageKit",
                seconds: within.as_secs(),
            })?
    }
}

async fn ask(connection: &Connection) -> Result<Vec<String>, ToolError> {
    let path = ManagerProxy::new(connection)
        .await
        .map_err(ToolError::PackageKit)?
        .create_transaction()
        .await
        .map_err(|error| ToolError::NoPackages(Some(error)))?;
    let told_about_it = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender("org.freedesktop.PackageKit")
        .interface(TRANSACTION)
        .path(path.clone())
        .build()
        .map_err(ToolError::PackageKit)?;

    let mut told = MessageStream::for_match_rule(told_about_it, connection, None)
        .await
        .map_err(ToolError::PackageKit)?;
    let transaction = TransactionProxy::builder(connection)
        .path(path)
        .build()
        .await
        .map_err(ToolError::PackageKit)?;

    transaction
        .set_hints(&HINTS)
        .await
        .map_err(ToolError::PackageKit)?;

    let listen = async {
        let mut packages = BTreeSet::new();
        let mut refusal = None;

        while let Some(signal) = told.next().await {
            let signal = signal.map_err(ToolError::PackageKit)?;
            let header = signal.header();
            let body = signal.body();

            match header.member().map(MemberName::as_str) {
                Some("Package") => {
                    let (_, id, _) = body
                        .deserialize::<(u32, String, String)>()
                        .map_err(ToolError::PackageKit)?;

                    if packages.len() < MOST_PACKAGES
                        && let Some(name) = id.split(';').next()
                    {
                        packages.insert(name.to_owned());
                    }
                }

                Some("ErrorCode") => {
                    let (_, said) = body
                        .deserialize::<(u32, String)>()
                        .map_err(ToolError::PackageKit)?;

                    refusal = Some(line(&said, LONGEST_REASON));
                }

                Some("Finished") => {
                    let (how, _) = body
                        .deserialize::<(u32, u32)>()
                        .map_err(ToolError::PackageKit)?;

                    return if how == DONE {
                        Ok(packages.into_iter().collect())
                    } else {
                        Err(ToolError::PackageKitRefused {
                            said: refusal.unwrap_or_else(|| format!("it ended with {how}")),
                        })
                    };
                }

                _ => {}
            }
        }

        Err(ToolError::NoPackages(None))
    };
    let begin = async {
        transaction
            .get_updates(NO_FILTER)
            .await
            .map_err(ToolError::PackageKit)
    };

    tokio::try_join!(listen, begin).map(|(packages, ())| packages)
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixStream;

    use zbus::{Guid, interface, object_server::SignalEmitter};

    use super::*;
    use crate::updates::Tools;

    const PATH: &str = "/1_aaaa";

    struct PretendPackageKit;

    struct PretendTransaction {
        is_willing: bool,
    }

    #[interface(name = "org.freedesktop.PackageKit")]
    impl PretendPackageKit {
        #[allow(clippy::unused_self)]
        fn create_transaction(&self) -> OwnedObjectPath {
            OwnedObjectPath::try_from(PATH).unwrap()
        }
    }

    #[interface(name = "org.freedesktop.PackageKit.Transaction")]
    impl PretendTransaction {
        #[allow(clippy::needless_pass_by_value, clippy::unused_self)]
        fn set_hints(&self, hints: Vec<String>) {
            assert_eq!(hints, HINTS);
        }

        async fn get_updates(
            &self,
            filter: u64,
            #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        ) {
            assert_eq!(filter, NO_FILTER);

            if self.is_willing {
                for id in ["zlib;1.3;arm64;stable", "bash;5.2;arm64;stable"] {
                    emitter.package(5, id, "").await.unwrap();
                }

                emitter.finished(DONE, 12).await.unwrap();
            } else {
                emitter.error_code(2, "no list yet").await.unwrap();
                emitter.finished(2, 12).await.unwrap();
            }
        }

        #[zbus(signal)]
        async fn package(
            emitter: &SignalEmitter<'_>,
            info: u32,
            id: &str,
            summary: &str,
        ) -> zbus::Result<()>;

        #[zbus(signal)]
        async fn error_code(emitter: &SignalEmitter<'_>, code: u32, said: &str)
        -> zbus::Result<()>;

        #[zbus(signal)]
        async fn finished(
            emitter: &SignalEmitter<'_>,
            how: u32,
            milliseconds: u32,
        ) -> zbus::Result<()>;
    }

    async fn asked(is_willing: bool) -> Result<Vec<String>, ToolError> {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let serving = Builder::unix_stream(theirs)
            .server(Guid::generate())
            .p2p()
            .serve_at("/org/freedesktop/PackageKit", PretendPackageKit)
            .serve_at(PATH, PretendTransaction { is_willing })
            .build();
        let asking = Builder::unix_stream(ours).p2p().build();

        let (_serving, asking) = tokio::try_join!(serving, asking).unwrap();

        Tools::none()
            .with_package_kit(PackageKit::Over(asking))
            .waiting_packages()
            .await
    }

    #[tokio::test]
    async fn package_kit_lists_what_waits_and_is_asked_for_nothing_else() {
        assert_eq!(asked(true).await.unwrap(), ["bash", "zlib"]);
    }

    #[tokio::test]
    async fn the_reason_of_package_kit_is_kept() {
        let refused = asked(false).await.unwrap_err();

        assert_eq!(refused.to_string(), "PackageKit refused: no list yet");
    }

    #[tokio::test]
    async fn a_computer_without_either_says_so() {
        let refused = Tools::none().waiting_packages().await.unwrap_err();

        assert!(matches!(refused, ToolError::NoPackages(None)));
    }
}
