//! A key made of its parts: the version and the variant of a UUID of version 7 stand in it whatever
//! the parts hold.

use loft_common::key::Key;

#[test]
fn a_key_of_parts_keeps_its_version_and_its_variant_whatever_the_parts_hold() {
    let all = Key::of_parts(u64::MAX, u16::MAX, u64::MAX);
    assert_eq!(all.to_string(), "ffffffff-ffff-7fff-bfff-ffffffffffff");
    let none = Key::of_parts(0, 0, 0);
    assert_eq!(none.to_string(), "00000000-0000-7000-8000-000000000000");
}
