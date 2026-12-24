// SPDX-License-Identifier: MIT
//! With the product's sender linked (`ZF_SENDER_LIB_DIR`) the tests that script the recording fake are not compiled. A full `cargo test` must
//! not report PASS for tests that did not run, so this one fails then and names what to run.

#[test]
fn the_recording_fake_is_linked() {
    assert!(
        engine_sender::LINKED_FAKE,
        "ZF_SENDER_LIB_DIR links the product's sender: tests/wrapper.rs, teardown.rs and alloc.rs did NOT run. `cargo test --test header` has \
         the checks that apply to it; its own tests are host/sender/test.sh"
    );
}
