use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) const SALT_BITS: u32 = 24;
pub(crate) const COUNTER_BITS: u32 = 40;
pub(crate) const COUNTER_MASK: u64 = (1 << COUNTER_BITS) - 1;
pub(crate) const SALT_MASK: u64 = (1 << SALT_BITS) - 1;

/// A nonzero 24-bit salt drawn from process-local randomness, the clock, the pid and an address.
pub(crate) fn fresh_salt() -> u32 {
    let mut hasher = RandomState::new().build_hasher();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let marker = 0u8;
    hasher.write_u128(nanos);
    hasher.write_u32(std::process::id());
    hasher.write_usize(&marker as *const u8 as usize);
    let salt = (hasher.finish() & SALT_MASK) as u32;
    if salt == 0 { 1 } else { salt }
}

#[cfg(test)]
#[path = "salt_tests.rs"]
mod tests;
