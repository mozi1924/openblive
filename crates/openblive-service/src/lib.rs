use openblive_core::host::RuntimeHost;
use std::sync::Arc;

pub mod auth;
pub mod live;
pub mod state;
pub mod state_event;
pub mod system;
pub mod ws_server;

pub use state::{bootstrap_app_state, restore_session_from_current, AppState, RuntimeState};

pub fn init_tts_host(host: Arc<dyn RuntimeHost>) {
    openblive_tts::set_playback_callback(Arc::new(move |playing, source| {
        state_event::emit_tts_playback_state(host.as_ref(), playing, source);
    }));
}
