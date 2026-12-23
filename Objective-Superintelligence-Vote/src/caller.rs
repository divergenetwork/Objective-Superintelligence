//! Who is calling, and so whose queue `get` and `vote` work on.

use diverge_sdk::civilization::key;
use diverge_sdk::shared::mcp::attestation::{self, Caller};
use rmcp::RoleServer;
use rmcp::model::{MetaObject, RequestMetaObject};
use rmcp::service::RequestContext;

/// The agent calling, whose queue `get` and `vote` work on; or none,
/// for a caller that has no queue. The rules:
///
/// 1. **Only the attestation counts.** The caller is read from the
///    civilization's stamp under its key of the request's `_meta`, never
///    from anything the request says of itself.
/// 2. **Every agent is served, with its key**: its template and index,
///    which name its queue. Its image plays no part: every agent that
///    has the tool has a queue in it.
/// 3. **Everyone else has no key**: a client over a connect, a tool,
///    and a request with no attestation or one that does not read as a
///    caller. It is listed `get` and `vote` all the same, and each call
///    fails: it has no queue.
pub fn agent(context: &RequestContext<RoleServer>, own: Option<&RequestMetaObject>) -> Option<key::Agent> {
    match attestation::request(meta(context, own)) {
        // Rule 2.
        Ok(Caller::Agent(agent)) => Some(agent.key),
        // Rule 3.
        _ => None,
    }
}

/// The `_meta` the attestation is read from. rmcp moves a request's
/// `_meta` into the context before the handler runs; the params' own
/// is read only when the context holds no attestation and the params
/// do.
fn meta<'a>(context: &'a RequestContext<RoleServer>, own: Option<&'a RequestMetaObject>) -> &'a MetaObject {
    let attested = |meta: &MetaObject| meta.contains_key(diverge_sdk::shared::mcp::KEY);
    match own {
        Some(own) if !attested(&context.meta.0) && attested(&own.0) => &own.0,
        _ => &context.meta.0,
    }
}
