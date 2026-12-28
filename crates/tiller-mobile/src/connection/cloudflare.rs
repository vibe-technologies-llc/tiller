use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use tiller_client::format::sentence;
use tiller_link::{Address, SignIn, WayBack};

use crate::{CloudflareSignInListener, MobileError, PrinterPass};

const THREAD_NAME: &str = "tiller-cloudflare";

#[derive(uniffi::Object)]
pub struct PrinterCloudflareSignIn {
    sign_in: Arc<SignIn>,
    cancelled: Arc<AtomicBool>,
}

impl Drop for PrinterCloudflareSignIn {
    fn drop(&mut self) {
        self.cancel();
    }
}

#[uniffi::export]
impl PrinterCloudflareSignIn {
    #[uniffi::constructor]
    pub fn start(
        away: String,
        app_link: String,
        listener: Box<dyn CloudflareSignInListener>,
    ) -> Result<Arc<Self>, MobileError> {
        let away: Address = away.parse().map_err(|_| MobileError::NotAnAddress)?;
        let sign_in = Arc::new(
            SignIn::start(away, WayBack::AppLink(app_link), SignIn::LASTS)
                .map_err(MobileError::LinkNotStarted)?,
        );
        let cancelled = Arc::new(AtomicBool::new(false));

        let (watching, stopped) = (Arc::clone(&sign_in), Arc::clone(&cancelled));

        thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || {
                if let Some(url) = watching.page_blocking()
                    && !stopped.load(Ordering::Relaxed)
                {
                    let _a_panic_is_the_front_ends_own =
                        catch_unwind(AssertUnwindSafe(|| listener.open_page(url)));
                }

                let outcome = watching.finish_blocking();

                if stopped.load(Ordering::Relaxed) {
                    return;
                }

                let _a_panic_is_the_front_ends_own =
                    catch_unwind(AssertUnwindSafe(|| match outcome {
                        Ok(pass) => listener.signed_in(Arc::new(PrinterPass(pass))),
                        Err(problem) => listener.failed(sentence(&problem.to_string())),
                    }));
            })
            .map_err(|problem| {
                sign_in.cancel();
                MobileError::ThreadNotStarted(problem)
            })?;

        Ok(Arc::new(Self { sign_in, cancelled }))
    }

    pub fn answer(&self, url: String) -> Result<(), MobileError> {
        self.sign_in.answer(&url).map_err(MobileError::Cloudflare)
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
        self.sign_in.cancel();
    }
}
