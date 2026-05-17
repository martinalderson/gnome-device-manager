//! Global tokio runtime, owned by the GUI process.
//!
//! GTK runs the main loop on the main thread via glib; async work happens on
//! the tokio runtime. Bridge async results back to the UI with
//! `glib::spawn_future_local` so they touch widgets on the main thread.

use std::sync::OnceLock;

use tokio::runtime::Runtime;

static RUNTIME: OnceLock<Runtime> = OnceLock::new();

/// Initialise the global runtime. Call exactly once from `main` before the
/// GTK loop starts.
pub fn init() {
    RUNTIME
        .set(
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .thread_name("gdm-worker")
                .build()
                .expect("failed to build tokio runtime"),
        )
        .map_err(|_| ())
        .expect("runtime already initialised");
}

#[allow(dead_code)] // wired in by the first async provider
pub fn handle() -> &'static tokio::runtime::Handle {
    RUNTIME
        .get()
        .expect("runtime::init() must be called before handle()")
        .handle()
}
