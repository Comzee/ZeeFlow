// SPDX-License-Identifier: MIT
//! The header (`host/sender/include/zf_sender.h`) against the Rust side: the same functions in the header, in `src/ffi.rs` and in the linked
//! library; the same layout of every struct, with the header compiled as C11 and as C++17; a library of another API version refused; and no
//! identifier that names a volume, with the scanner shown to see planted ones.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

fn sender_dir() -> PathBuf {
    PathBuf::from(env!("ZF_SENDER_DIR"))
}

fn header() -> String {
    std::fs::read_to_string(sender_dir().join("include/zf_sender.h")).expect("the header")
}

fn source(file: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(file)).expect("a source file")
}

/// The text without its comments (no string of these files holds a comment mark).
fn code(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("/*").into_iter().chain(rest.find("//")).min() {
        out.push_str(&rest[..i]);
        out.push(' ');
        let end = if rest[i..].starts_with("/*") { "*/" } else { "\n" };
        rest = rest[i..].find(end).map_or("", |e| &rest[i + e + end.len()..]);
    }
    out + rest
}

fn identifiers(code: &str) -> impl Iterator<Item = &str> {
    code.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').filter(|w| !w.is_empty())
}

/// The `zf_` functions of a C or Rust text: a name followed by "(".
fn functions(text: &str) -> BTreeSet<String> {
    let code = code(text);
    code.match_indices('(')
        .filter_map(|(i, _)| code[..i].rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_').next())
        .filter(|name| name.starts_with("zf_"))
        .map(str::to_string)
        .collect()
}

fn library_functions() -> BTreeSet<String> {
    let out = Command::new("nm").args(["-g", "--defined-only", env!("ZF_SENDER_LINKED_LIB")]).output().expect("nm");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.split_once(" T ").map(|(_, name)| name.to_string()))
        .filter(|name| name.starts_with("zf_") && !name.starts_with("zf_fake_"))
        .collect()
}

#[test]
fn the_header_the_binding_and_the_library_have_the_same_functions() {
    let want: BTreeSet<String> = [
        "zf_api_version", "zf_result_name", "zf_fill_silence", "zf_pack_dsd", "zf_sender_create", "zf_sender_destroy", "zf_output_open", "zf_output_set_format", "zf_output_start",
        "zf_output_stop", "zf_output_close", "zf_output_get_status",
    ]
    .map(str::to_string)
    .into();
    assert_eq!(functions(&header()), want, "a change of the interface is a change of this list, of the binding and of the version");
    assert_eq!(functions(&source("ffi.rs")), want, "src/ffi.rs");
    assert_eq!(library_functions(), want, "the linked library");
}

/// The identifiers that name a volume-like thing.
fn volume_names(text: &str) -> Vec<String> {
    let bad = |id: &&str| ["vol", "gain", "atten", "level", "loud", "db_"].iter().any(|w| id.to_ascii_lowercase().contains(w));
    identifiers(&code(text)).filter(bad).map(str::to_string).collect()
}

#[test]
fn nothing_in_the_interface_names_a_volume() {
    assert!(header().contains("NO VOLUME"), "the rule is written in the header");
    assert_eq!(volume_names(&header()), [""; 0]);
    for file in ["ffi.rs", "sender.rs", "types.rs", "lib.rs"] {
        assert_eq!(volume_names(&source(file)), [""; 0], "src/{file}");
    }
    for name in ["zf_output_set_volume", "zf_output_set_gain", "zf_sender_set_attenuation", "zf_output_set_level", "zf_output_db_step"] {
        let planted = header().replace("zf_result zf_output_close", &format!("zf_result {name}(zf_output *o, int v);\nzf_result zf_output_close"));
        assert_eq!(volume_names(&planted), [name], "the scanner is blind to it");
        assert!(functions(&planted).contains(name));
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("header-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(cmd: &mut Command) -> String {
    let out = cmd.output().unwrap_or_else(|e| panic!("cannot run {cmd:?}: {e}"));
    assert!(out.status.success(), "{cmd:?}:\n{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// "name size align" and "name.field offset" of each struct, as Rust sees them, and the C statements that print the same.
macro_rules! layout {
    ($($c:literal = $rust:ident { $($field:ident),+ })+) => {{
        let mut rust = String::new();
        let mut c = String::new();
        $(
            rust += &format!("{} {} {}\n", $c, size_of::<engine_sender::ffi::$rust>(), align_of::<engine_sender::ffi::$rust>());
            c += &format!("printf(\"{0} %zu %zu\\n\", sizeof({0}), ALIGN({0}));\n", $c);
            $(
                rust += &format!("{}.{} {}\n", $c, stringify!($field), core::mem::offset_of!(engine_sender::ffi::$rust, $field));
                c += &format!("printf(\"{0}.{1} %zu\\n\", offsetof({0}, {1}));\n", $c, stringify!($field));
            )+
        )+
        (rust, c)
    }};
}

#[test]
fn every_struct_has_the_same_layout_in_c_in_cpp_and_in_rust() {
    let (rust, prints) = layout! {
        "zf_output_options" = ZfOutputOptions { struct_size, realtime, stream_cpu, event_cpu }
        "zf_block" = ZfBlock { data, bytes }
        "zf_event" = ZfEvent { kind, reason, count }
        "zf_callbacks" = ZfCallbacks { struct_size, reserved, pull, event, user }
        "zf_output_status" = ZfOutputStatus { state, last_reason, blocks, bytes, underruns, connects, disconnects, queued_frames }
    };
    let program = format!(
        "#include \"zf_sender.h\"\n#include <stdio.h>\n#ifdef __cplusplus\n#define ALIGN alignof\n#else\n#define ALIGN _Alignof\n#endif\n\
         int main(void) {{\n{prints}printf(\"%u %u %u\\n\", ZF_SENDER_API_VERSION, ZF_FRAME_BYTES, ZF_MAX_BLOCK_BYTES);\nreturn 0;\n}}\n"
    );
    use engine_sender::ffi::{ZF_FRAME_BYTES, ZF_MAX_BLOCK_BYTES, ZF_SENDER_API_VERSION};
    let want = format!("{rust}{ZF_SENDER_API_VERSION} {ZF_FRAME_BYTES} {ZF_MAX_BLOCK_BYTES}\n");
    let dir = scratch("layout");
    for (compiler, std, name) in [("cc", "-std=c11", "layout.c"), ("c++", "-std=c++17", "layout.cpp")] {
        let (file, exe) = (dir.join(name), dir.join(format!("{name}.out")));
        std::fs::write(&file, &program).unwrap();
        run(Command::new(compiler).args([std, "-Wall", "-Wextra", "-Werror", "-pedantic", "-I"]).arg(sender_dir().join("include")).arg(&file).arg("-o").arg(&exe));
        assert_eq!(run(&mut Command::new(&exe)), want, "{name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_library_of_another_api_version_is_refused_before_any_other_call() {
    let dir = scratch("abi");
    // every function but the version ends the program
    let stubs: String = functions(&header()).iter().filter(|f| *f != "zf_api_version").map(|f| format!("void {f}(void) {{ abort(); }}\n")).collect();
    std::fs::write(dir.join("other.c"), format!("#include <stdlib.h>\nunsigned zf_api_version(void) {{ return 1; }}\n{stubs}")).unwrap();
    run(Command::new("cc").args(["-c", "-fno-builtin"]).arg(dir.join("other.c")).arg("-o").arg(dir.join("other.o")));
    run(Command::new("ar").arg("crs").arg(dir.join("libzfsender.a")).arg(dir.join("other.o")));
    let answer = run(Command::new(std::env::var("CARGO").expect("cargo sets CARGO for its tests"))
        .args(["run", "--offline", "--locked", "-q", "--example", "abi_probe", "--manifest-path", concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")])
        .arg("--target-dir")
        .arg(dir.join("target"))
        .env("ZF_SENDER_LIB_DIR", &dir));
    assert_eq!(answer.trim(), "Some(AbiMismatch { library: 1 })");
    let _ = std::fs::remove_dir_all(&dir);
}
