use openblive_bili::client::BiliClient;
use serde::Deserialize;
use serde_json::Value;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use tokio::sync::broadcast;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait WsServerBackend: Send + Sync + 'static {
    fn dispatch_action<'a>(
        &'a self,
        action: &'a str,
        params: Value,
    ) -> BoxFuture<'a, Result<Value, String>>;
    fn fetch_recent_danmu<'a>(&'a self) -> BoxFuture<'a, Vec<Value>>;
    fn current_room_and_cookie<'a>(&'a self) -> BoxFuture<'a, Option<(String, String)>>;
}

#[derive(Clone)]
pub struct WsServerConfig {
    pub enabled: bool,
    pub listen_addr: String,
    pub auth_token: String,
    pub bypass_token_for_loopback: bool,
}

pub struct WsServerParams {
    pub listen_addr: String,
    pub auth_token: String,
    pub bypass_token_for_loopback: bool,
    pub danmu_tx: broadcast::Sender<Value>,
    pub client: BiliClient,
    pub config_path: PathBuf,
    pub resource_dirs: Vec<PathBuf>,
    pub backend: Arc<dyn WsServerBackend>,
}

#[derive(Clone)]
pub(crate) struct WsServerRuntimeState {
    pub(crate) auth_token: String,
    pub(crate) bypass_token_for_loopback: bool,
    pub(crate) danmu_tx: broadcast::Sender<Value>,
    pub(crate) client: BiliClient,
    pub(crate) config_path: PathBuf,
    pub(crate) resource_dirs: Vec<PathBuf>,
    pub(crate) backend: Arc<dyn WsServerBackend>,
}

#[derive(Deserialize, Default)]
pub(crate) struct TokenQuery {
    pub(crate) token: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct CompatIncomingFrame {
    pub(crate) cmd: i64,
    #[allow(dead_code)]
    pub(crate) data: Option<Value>,
}

#[derive(Deserialize)]
pub(crate) struct RawActionFrame {
    #[serde(default)]
    pub(crate) id: Option<Value>,
    pub(crate) action: String,
    #[serde(default)]
    pub(crate) params: Value,
}

#[derive(Default)]
pub(crate) struct CompatSessionState {
    pub(crate) joined: bool,
}
