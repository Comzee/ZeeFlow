// SPDX-License-Identifier: MIT
//! What build.rs refuses. The recording fake never gets into a product build quietly: without `ZF_SENDER_LIB_DIR` a release build is refused,
//! and `ZF_SENDER_ALLOW_FAKE=1` is the explicit opt-in. A musl target is refused with the reason.
//!
//! Each case builds this very crate in a scratch target directory.

use std::path::PathBuf;
use std::process::Command;

/// (built, stderr, target directory)
fn build(tag: &str, args: &[&str], allow: Option<&str>) -> (bool, String, PathBuf) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{tag}-{}", std::process::id()));
    let mut cmd = Command::new(std::env::var("CARGO").expect("cargo sets CARGO for its tests"));
    cmd.args(["build", "--offline", "--locked", "--manifest-path", concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"), "--target-dir"]);
    cmd.arg(&dir).args(args).env_remove("ZF_SENDER_LIB_DIR").env_remove("ZF_SENDER_ALLOW_FAKE");
    if let Some(v) = allow {
        cmd.env("ZF_SENDER_ALLOW_FAKE", v);
    }
    let out = cmd.output().expect("run cargo");
    (out.status.success(), String::from_utf8_lossy(&out.stderr).into_owned(), dir)
}

#[test]
fn a_release_build_without_the_products_library_is_refused() {
    for (tag, allow) in [("none", None), ("zero", Some("0")), ("true", Some("true")), ("empty", Some(""))] {
        let (built, stderr, dir) = build(tag, &["--release"], allow);
        assert!(!built, "ZF_SENDER_ALLOW_FAKE={allow:?} was taken as the opt-in");
        assert!(stderr.contains("a release build needs the product's sender: set ZF_SENDER_LIB_DIR"), "refused for another reason:\n{stderr}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn the_opt_in_builds_the_fake_and_warns() {
    let (built, stderr, dir) = build("allow", &["--release"], Some("1"));
    assert!(built, "{stderr}");
    assert!(stderr.contains("links the recording fake (ZF_SENDER_ALLOW_FAKE=1): not a product build"), "no warning:\n{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_musl_target_is_refused() {
    let (built, stderr, dir) = build("musl", &["--target", "x86_64-unknown-linux-musl"], None);
    assert!(!built);
    assert!(stderr.contains("does not link into a musl program") && stderr.contains("Refusing a musl target"), "refused for another reason:\n{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}
