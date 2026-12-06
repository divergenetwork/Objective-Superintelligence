//! The queue: a vote put in, read, and taken out.
//!
//! A vote is one decision in one voter's queue, and one row. The
//! rules of its life:
//!
//! 1. **It is made by the API's `POST`**, with its decision, under the
//!    id the API drew for it: see [`put`].
//! 2. **It is read once.** [`next`] hands a voter its oldest unread
//!    vote and marks it read, so the next call hands the one after it,
//!    or nothing. A read vote stays, for the voter's vote to find.
//! 3. **It is taken out once**, by whichever comes first: the voter's
//!    vote ([`claim_for`]), or the API's request let go of before the
//!    vote ([`claim`]). Taking it out is a delete, and only one delete
//!    finds the row, so any two of these that cross are settled by the
//!    database.
//! 4. **Its id is written as eight lowercase hex digits**, by
//!    [`spelled`], where `get` hands it to the voter, and read back by
//!    [`parsed`], where `vote` takes it.

use sqlx::{PgPool, Row as _};

/// Put a decision, its content and its questions each as JSON text,
/// in the queue of the agent `template` and `index`, as the vote `id`;
/// whether it was put. It is not where `id` is in use already, and
/// nothing changes.
pub async fn put(pool: &PgPool, id: u32, template: &str, index: u64, content: &str, questions: &str) -> Result<bool, sqlx::Error> {
    let put = sqlx::query(
        "insert into osi_votes (id, voter_template, voter_index, content, questions)
         values ($1, $2, $3, $4, $5)
         on conflict (id) do nothing",
    )
    .bind(i64::from(id))
    .bind(template)
    .bind(index as i64)
    .bind(content)
    .bind(questions)
    .execute(pool)
    .await?;
    Ok(put.rows_affected() == 1)
}

/// A vote as a voter reads it: its id, and its decision's content and
/// questions as the JSON text they were stored as.
pub struct Read {
    /// The vote's id.
    pub id: u32,
    /// The decision's content.
    pub content: String,
    /// The decision's questions.
    pub questions: String,
}

/// The oldest unread vote of the agent `template` and `index`, marked
/// read; or none.
pub async fn next(pool: &PgPool, template: &str, index: u64) -> Result<Option<Read>, sqlx::Error> {
    let row = sqlx::query(
        "update osi_votes set read = true where id = (
            select id from osi_votes where voter_template = $1 and voter_index = $2 and not read
            order by position limit 1 for update skip locked
        ) returning id, content, questions",
    )
    .bind(template)
    .bind(index as i64)
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else { return Ok(None) };
    Ok(Some(Read {
        id: row.try_get::<i64, _>("id")? as u32,
        content: row.try_get("content")?,
        questions: row.try_get("questions")?,
    }))
}

/// The questions of the vote `id`, as JSON text, where the vote is
/// the agent `template` and `index`'s; or none. Another agent's vote
/// is none, as an absent one is.
pub async fn questions(pool: &PgPool, id: u32, template: &str, index: u64) -> Result<Option<String>, sqlx::Error> {
    let row = sqlx::query("select questions from osi_votes where id = $1 and voter_template = $2 and voter_index = $3")
        .bind(i64::from(id))
        .bind(template)
        .bind(index as i64)
        .fetch_optional(pool)
        .await?;
    row.map(|row| row.try_get("questions")).transpose()
}

/// Take the vote `id` out, for the voter's vote, where it is the
/// agent `template` and `index`'s; whether it was there to take.
pub async fn claim_for(pool: &PgPool, id: u32, template: &str, index: u64) -> Result<bool, sqlx::Error> {
    let deleted = sqlx::query("delete from osi_votes where id = $1 and voter_template = $2 and voter_index = $3").bind(i64::from(id)).bind(template).bind(index as i64).execute(pool).await?;
    Ok(deleted.rows_affected() == 1)
}

/// Take the vote `id` out, where it is still there, for the API: its
/// request let go of before the vote.
pub async fn claim(pool: &PgPool, id: u32) -> Result<(), sqlx::Error> {
    sqlx::query("delete from osi_votes where id = $1").bind(i64::from(id)).execute(pool).await?;
    Ok(())
}

/// A vote's id as it is handed out: eight lowercase hex digits.
pub fn spelled(id: u32) -> String {
    format!("{id:08x}")
}

/// A vote's id from its eight hex digits; or none, for any text that
/// is not eight hex digits, which names no vote.
pub fn parsed(text: &str) -> Option<u32> {
    if text.len() != 8 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(text, 16).ok()
}
