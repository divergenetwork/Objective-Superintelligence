//! A random number, without a crate.

use std::hash::{BuildHasher as _, Hasher as _};

/// A random number. The standard library draws each thread's hasher
/// keys at random once, so that a map's order cannot be predicted, and
/// gives every new `RandomState` the next key; a new hasher's output
/// with nothing hashed, a SipHash of that key, therefore differs,
/// unpredictably, from one call to the next. It is random enough for
/// the two things it is used for: keeping any one option of a choice
/// from being first, and drawing a vote's id, which only has to be
/// unlikely to be one in use, since an id in use is drawn again.
pub fn random() -> u64 {
    std::collections::hash_map::RandomState::new().build_hasher().finish()
}
