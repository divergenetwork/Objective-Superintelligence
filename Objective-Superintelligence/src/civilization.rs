//! The civilization, as the agent reaches it.

use std::fmt::Display;
use std::future::Future;

use diverge_sdk::container_proxy::inside::Client;
use diverge_sdk::wire::client::handle::Handle;
use tokio::sync::Mutex;

use crate::fault::Fault;

/// The agent's one connection to the civilization, through the proxy beside
/// it: dialled when a decision first needs it, kept, and dialled again
/// after it is found dead.
#[derive(Default)]
pub struct Civilization {
    /// The proxy, from the inside.
    client: Client,
    /// The connection, once made, and how many were made before it.
    held: Mutex<(u64, Option<Handle>)>,
}

impl Civilization {
    /// The connection held, or a new one where none is or the one held
    /// is `dead`; and which it is. One dial at a time, so that requests
    /// which find the same connection dead share the new one.
    async fn handle(&self, dead: Option<u64>) -> Result<(u64, Handle), Fault> {
        let mut held = self.held.lock().await;
        if let (number, Some(handle)) = &*held
            && dead != Some(*number)
        {
            return Ok((*number, handle.clone()));
        }
        let handle = self.client.civilization().await.map_err(|error| Fault::Settled(format!("the civilization could not be reached: {error}")))?;
        *held = (held.0 + 1, Some(handle.clone()));
        Ok((held.0, handle))
    }

    /// Open a request on the civilization: `open`, handed the
    /// connection. The rules:
    ///
    /// 1. The connection held is tried first.
    /// 2. A request that does not open on it has reached nobody: the
    ///    connection is gone. A new one is dialled, and the request
    ///    opened on that, once.
    /// 3. A request that does not open on the new one either is the
    ///    failure.
    pub async fn open<T, E, F, O>(&self, open: F) -> Result<T, Fault>
    where
        E: Display,
        F: Fn(Handle) -> O,
        O: Future<Output = Result<T, E>>,
    {
        // Rule 1.
        let (number, handle) = self.handle(None).await?;
        if let Ok(opened) = open(handle).await {
            return Ok(opened);
        }
        // Rule 2.
        let (_, handle) = self.handle(Some(number)).await?;
        // Rule 3.
        open(handle).await.map_err(|error| Fault::Settled(format!("the request could not be sent to the civilization: {error}")))
    }
}
