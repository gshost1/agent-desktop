use super::*;

#[test]
fn a_fresh_salt_is_nonzero_and_fits_24_bits() {
    for _ in 0..200 {
        let salt = fresh_salt();
        assert!(salt != 0);
        assert!(u64::from(salt) <= SALT_MASK);
    }
}
