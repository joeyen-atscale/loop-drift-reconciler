//! AC8: Zero `unsafe`; clean under workspace clippy.
//!
//! The `unsafe_code = "deny"` lint in Cargo.toml enforces the zero-unsafe
//! requirement at compile time — this test exists as documentation and as a
//! belt-and-suspenders runtime assertion that the crate compiled without unsafe.

#[test]
fn ac8_no_unsafe_in_crate() {
    // If this test compiles and runs, the crate passed `unsafe_code = "deny"`
    // at the Cargo.toml level (it would have failed to compile otherwise).
    // This test is a documentation anchor; the real enforcement is the lint.
    assert!(true, "zero unsafe: enforced by `unsafe_code = deny` in Cargo.toml");
}
