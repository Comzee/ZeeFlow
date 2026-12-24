// SPDX-License-Identifier: MIT
//! Links the sender into the engine.
//!
//! * `ZF_SENDER_LIB_DIR=<dir>` names a directory with `libzfsender.a`, the product's sender (`host/sender/build.sh`): it is linked, and an
//!   absent file is an error, never a quiet fall back to the fake.
//! * Without it the recording fake (`host/sender/fake`) is compiled with the system C++ compiler (`CXX`, default `c++`; `AR`, default `ar`;
//!   `CC`, default `cc`, for the tests' counting allocator) and linked, and the cfg `zf_fake` is set: the crate then has the fake's
//!   control API (`engine_sender::fake`) and `LINKED_FAKE` is true. A release-profile build without `ZF_SENDER_LIB_DIR` is REFUSED, unless
//!   `ZF_SENDER_ALLOW_FAKE=1` says the fake is meant (`cargo test --release`), and then it still warns.
//!
//! The process that hosts the sender is a glibc program (static with `crt-static` in a RAM image): the system's C++ compiler builds the sender
//! against glibc and its libstdc++, and that does not link into a musl program. A musl target is refused here, with the reason.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

const MUSL_REFUSAL: &str = "engine-sender: the process that hosts the sender is a glibc program (x86_64-unknown-linux-gnu, static with \
crt-static): the C++ library is built against glibc and does not link into a musl program. Refusing a musl target.";

const FAKE_REFUSAL: &str = "engine-sender: a release build needs the product's sender: set ZF_SENDER_LIB_DIR=<dir with libzfsender.a> \
(host/sender/build.sh). Without it the crate would link the recording fake, which is for tests and never the product. To build or test the \
fake in the release profile on purpose, set ZF_SENDER_ALLOW_FAKE=1.";

/// The fake: its own source and the sender's C interface, which it shares.
const FAKE_SOURCES: [&str; 3] = ["fake/zf_sender_fake.cpp", "src/api.cpp", "src/endpoint.cpp"];

fn main() {
    println!("cargo:rustc-check-cfg=cfg(zf_fake)");
    for var in ["ZF_SENDER_LIB_DIR", "ZF_SENDER_ALLOW_FAKE", "CXX", "CC", "AR"] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("musl") {
        panic!("{MUSL_REFUSAL}");
    }
    let sender = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("../../../sender");
    for dir in ["include", "src", "fake"] {
        println!("cargo:rerun-if-changed={}", sender.join(dir).display());
    }
    println!("cargo:rustc-env=ZF_SENDER_DIR={}", sender.display());

    let lib = match env::var("ZF_SENDER_LIB_DIR") {
        Ok(dir) if !dir.is_empty() => {
            let lib = Path::new(&dir).join("libzfsender.a");
            if !lib.is_file() {
                panic!("engine-sender: ZF_SENDER_LIB_DIR={dir} has no libzfsender.a");
            }
            println!("cargo:rerun-if-changed={}", lib.display());
            println!("cargo:rustc-link-search=native={dir}");
            println!("cargo:rustc-link-lib=static=zfsender");
            lib
        }
        _ => {
            let release = env::var("PROFILE").as_deref() == Ok("release");
            if release && env::var("ZF_SENDER_ALLOW_FAKE").as_deref() != Ok("1") {
                panic!("{FAKE_REFUSAL}");
            }
            let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
            let lib = archive(&out, "zfsender_fake", &FAKE_SOURCES.map(|s| compile(&sender, s, &out)));
            // The counting allocator is its own library, NOT linked into the crate: a test program that wants it names it
            // (`#[link(name = "zf_alloc_count", kind = "static")]`, tests/alloc.rs).
            archive(&out, "zf_alloc_count", &[compile(&sender, "fake/alloc_count.c", &out)]);
            println!("cargo:rustc-cfg=zf_fake");
            println!("cargo:rustc-link-search=native={}", out.display());
            println!("cargo:rustc-link-lib=static=zfsender_fake");
            if release {
                println!("cargo:warning=engine-sender links the recording fake (ZF_SENDER_ALLOW_FAKE=1): not a product build");
            }
            lib
        }
    };
    println!("cargo:rustc-link-lib=stdc++");
    println!("cargo:rustc-env=ZF_SENDER_LINKED_LIB={}", lib.display());
}

fn tool(var: &str, default: &str) -> String {
    env::var(var).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| default.to_string())
}

fn run(cmd: &mut Command, what: &str) {
    let status = cmd.status().unwrap_or_else(|e| panic!("engine-sender: cannot run {what}: {e}"));
    if !status.success() {
        panic!("engine-sender: {what} failed ({status})");
    }
}

/// Compiles one source of `sender/` into an object in `out`.
fn compile(sender: &Path, source: &str, out: &Path) -> PathBuf {
    let path = sender.join(source);
    let object = out.join(path.with_extension("o").file_name().expect("a file name"));
    let (tool, flags): (String, &[&str]) = if source.ends_with(".c") {
        (tool("CC", "cc"), &["-std=c11"])
    } else {
        (tool("CXX", "c++"), &["-std=c++20", "-pthread"])
    };
    run(
        Command::new(&tool)
            .args(flags)
            .args(["-O2", "-Wall", "-Wextra", "-Werror", "-fPIC", "-c", "-I"])
            .arg(sender.join("include"))
            .arg(&path)
            .arg("-o")
            .arg(&object),
        &format!("{tool} on {}", path.display()),
    );
    object
}

fn archive(out: &Path, name: &str, objects: &[PathBuf]) -> PathBuf {
    let lib = out.join(format!("lib{name}.a"));
    let _ = std::fs::remove_file(&lib);
    let ar = tool("AR", "ar");
    run(Command::new(&ar).arg("crs").arg(&lib).args(objects), &format!("{ar} crs"));
    lib
}
