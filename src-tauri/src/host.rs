pub use openblive_core::host::RuntimeHost;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Clone)]
pub struct TauriRuntimeHost {
    app: AppHandle,
}

impl TauriRuntimeHost {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl RuntimeHost for TauriRuntimeHost {
    fn emit_event(&self, event: &str, payload: Value) {
        let _ = self.app.emit(event, payload);
    }

    fn refresh_tray(&self) {
        crate::tray::refresh_tray_menu(&self.app);
    }

    fn resource_dirs(&self) -> Vec<PathBuf> {
        self.app.path().resource_dir().into_iter().collect()
    }
}

pub fn runtime_host(app: &AppHandle) -> Arc<dyn RuntimeHost> {
    Arc::new(TauriRuntimeHost::new(app.clone()))
}
