use serde_json::Value;
use std::path::PathBuf;

pub trait RuntimeHost: Send + Sync + 'static {
    fn emit_event(&self, event: &str, payload: Value);
    fn refresh_tray(&self) {}
    fn resource_dirs(&self) -> Vec<PathBuf> {
        Vec::new()
    }
}

pub struct NoopRuntimeHost;

impl RuntimeHost for NoopRuntimeHost {
    fn emit_event(&self, _event: &str, _payload: Value) {}
}
