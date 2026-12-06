//! The table, made where absent, and emptied.

use sqlx::PgPool;

/// Every statement that readies the queue, in order. The rules:
///
/// 1. **The table is made where absent**, and so is its index, so
///    ensuring them again is nothing.
/// 2. **A vote is one row.** `osi_votes` holds the voter it is put
///    to, by its template and index, and the decision's content and
///    questions, each as the JSON text the request carried, so the
///    order of every member is kept. There is no other table.
/// 3. **A vote's id is a random 32-bit number**, held in a `bigint`
///    since Postgres has no unsigned type. `position` is the order
///    the votes were made in, which is the order a queue is read in.
/// 4. **Whatever is there is deleted.** A vote lives only as long as
///    the API's request that put it in and waits for it, and that
///    request is this program's. Rows found when the pool is first
///    made are a previous run's, whose requests ended with it.
const STATEMENTS: [&str; 3] = [
    "create table if not exists osi_votes (
        id bigint primary key,
        position bigserial not null,
        voter_template text not null,
        voter_index bigint not null,
        content text not null,
        questions text not null,
        read boolean not null default false
    )",
    "create index if not exists osi_votes_by_voter on osi_votes (voter_template, voter_index, read, position)",
    "delete from osi_votes",
];

/// Ready the queue: see [`STATEMENTS`].
pub async fn ensure(pool: &PgPool) -> Result<(), sqlx::Error> {
    for statement in STATEMENTS {
        sqlx::query(statement).execute(pool).await?;
    }
    Ok(())
}
