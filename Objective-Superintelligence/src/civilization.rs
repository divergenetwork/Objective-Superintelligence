//! The civilization, as the agent reaches it.

use diverge_sdk::container_proxy::inside::{Client, Error};
use diverge_sdk::wire::client::handle::Handle;
use tokio::sync::Mutex;

/// The agent's one connection to the civilization, through the proxy beside
/// it: dialled when a decision first needs it, kept, and dialled again
/// after it is found dead.
#[derive(Default)]
pub struct Civilization {
    /// The proxy, from the inside.
    client: Client,
    /// The connection, once made.
    handle: Mutex<Option<Handle>>,
}

impl Civilization {
    /// The connection: the one held, or a new one.
    pub async fn handle(&self) -> Result<Handle, Error> {
        let mut held = self.handle.lock().await;
        if let Some(handle) = held.as_ref() {
            return Ok(handle.clone());
        }
        let handle = self.client.civilization().await?;
        *held = Some(handle.clone());
        Ok(handle)
    }

    /// Forget the connection, so the next decision dials: what a
    /// request that could not even be opened on it, whose body could
    /// not be written because the connection failed, or whose stream
    /// broke off because the connection went away, calls for; not a
    /// body cut short because the civilization had already answered. Nothing
    /// is dialled here, and nothing is tried again.
    pub async fn forget(&self) {
        *self.handle.lock().await = None;
    }
}
