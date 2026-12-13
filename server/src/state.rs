//! Shared application state.
//!
//! One cheaply-clonable struct handed to every handler via axum's `State`.
//! The `PushSender` is injected (rather than constructed inside) so the
//! integration tests can substitute a recording implementation and assert
//! that the offline-member push hook actually fires.

use std::sync::Arc;

use sqlx::PgPool;

use crate::calls::CallRegistry;
use crate::config::Config;
use crate::handlers_transcript::Transcriptions;
use crate::keyring::Keyring;
use crate::lookups::WeatherCache;
use crate::push::PushSender;
use crate::registry::Registry;
use crate::storage::Storage;
use crate::subscriptions::StorageHolds;

/// Everything a request handler needs. All fields are shared handles, so
/// `Clone` is a few `Arc` bumps.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub registry: Arc<Registry>,
    /// The calls in flight — ringing or answered — and the last few that
    /// ended. In memory only: a call does not survive a restart, and its
    /// only durable trace is the record written when it ends
    /// (docs/protocol.md, "Voice calls").
    pub calls: Arc<CallRegistry>,
    pub push: Arc<dyn PushSender>,
    pub cfg: Arc<Config>,
    /// Where attachment bytes live. On disk, not in PostgreSQL — see
    /// migration 0009.
    pub storage: Storage,
    /// The data keys every stored value is sealed under, unwrapped by the
    /// server key (#59, docs/protocol.md, "Stored encrypted"). Started —
    /// every key loaded and checked — before the state is built.
    pub keys: Arc<Keyring>,
    /// Shared client for outbound calls (today: the assistant). One rather
    /// than one-per-request, so the connection pool and the TLS session
    /// cache are actually reused.
    pub http: reqwest::Client,
    /// The transcription calls in flight, one per attachment, and the slots
    /// that bound how many run at once (docs/protocol.md, "Transcripts on
    /// request"). In memory only: a restart loses at most the calls in
    /// flight, whose askers see them fail and ask again.
    pub transcriptions: Arc<Transcriptions>,
    /// Forecasts the assistant looked up, kept half an hour by rounded
    /// coordinates for Open-Meteo's courtesy (docs/protocol.md, "Looking
    /// things up"). Never search results, and never a place name.
    pub lookup_cache: Arc<WeatherCache>,
    /// The bytes paid families' uploads in flight hold against their
    /// storage allowance (docs/protocol.md, "Paid families"). In memory
    /// only: a restart ends the uploads it counts.
    pub storage_holds: Arc<StorageHolds>,
}

impl AppState {
    /// Assemble the state; the registry's per-connection queue size comes
    /// from `[limits] ws_send_queue`.
    pub fn new(
        pool: PgPool,
        cfg: Arc<Config>,
        push: Arc<dyn PushSender>,
        keys: Arc<Keyring>,
    ) -> Self {
        let registry = Arc::new(Registry::new(cfg.limits.ws_send_queue));
        let calls = Arc::new(CallRegistry::new());
        let storage = Storage::new(cfg.storage.attachments_dir.clone());
        // Timed by SILENCE, not by length (#164): a large model streaming a
        // long answer is slow by nature, and cutting it off mid-sentence is
        // worse than waiting — so an answer that keeps arriving runs until
        // `[ai] max_call_secs`, and only a provider that sends nothing for
        // `[ai] timeout_secs` is given up on. Both the operator's, because
        // how slow a deployment is depends on whose it is.
        let http = crate::ai::provider_client(
            std::time::Duration::from_secs(cfg.ai.timeout_secs),
            std::time::Duration::from_secs(cfg.ai.max_call_secs),
        );
        Self {
            pool,
            registry,
            calls,
            push,
            cfg,
            http,
            storage,
            keys,
            transcriptions: Arc::new(Transcriptions::default()),
            lookup_cache: Arc::new(WeatherCache::default()),
            storage_holds: Arc::new(StorageHolds::default()),
        }
    }
}
