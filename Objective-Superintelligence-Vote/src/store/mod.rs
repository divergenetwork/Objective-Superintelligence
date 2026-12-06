//! The voters' queues, in the tool's database.
//!
//! One table: [`schema`] makes it; [`queue`] puts a vote in its
//! voter's queue, hands a voter the next one, and takes votes out
//! again. A vote is one row, holding its decision.

pub mod queue;
mod schema;

use diverge_sdk::container_proxy::inside::{Client, Scope};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tokio::sync::OnceCell;

use crate::failure::Failure;

/// The pool, made on the first use that needs the database, with the
/// table ensured and emptied. The database is the tool's compartment
/// of the scope `template`, as its owner: the tool is one container
/// for every agent that declares its template, and runs for no one
/// agent, so it has no compartment of the scope `instance`, and its
/// template's is its alone. A failure leaves nothing behind, so the
/// next use tries again.
#[derive(Default)]
pub struct Store {
    pool: OnceCell<PgPool>,
}

impl Store {
    /// The pool, through the proxy's loopback pgwire.
    pub async fn pool(&self, client: &Client) -> Result<&PgPool, Failure> {
        self.pool
            .get_or_try_init(|| async {
                let pool = PgPoolOptions::new().max_connections(8).connect(&client.postgres_url(Scope::Template)).await?;
                schema::ensure(&pool).await?;
                Ok::<_, Failure>(pool)
            })
            .await
    }
}
