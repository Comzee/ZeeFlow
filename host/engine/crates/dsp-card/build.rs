// SPDX-License-Identifier: MIT
//! With the `cuda` feature: compiles card/card.cu with nvcc into a static library. Without it: nothing.
//!
//! The CUDA runtime is linked statically and looks for the driver when the program starts, so one program runs with
//! and without a card.
// SOURCE: public | NVIDIA, NVCC guide §6.6 and CUDA C++ Best Practices Guide §17 (static runtime, testing for a card)
use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=card/card.cu");
    println!("cargo:rerun-if-changed=card/card.h");
    println!("cargo:rerun-if-env-changed=CUDA_PATH");
    if env::var_os("CARGO_FEATURE_CUDA").is_none() { return; }

    let root = [env::var("CUDA_PATH").unwrap_or_default(), "/opt/cuda".into(), "/usr/local/cuda".into()]
        .into_iter().map(PathBuf::from).find(|p| p.join("bin/nvcc").exists())
        .expect("feature `cuda` needs the CUDA compiler: set CUDA_PATH to the folder that holds bin/nvcc, or build without the feature");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let run = |program: PathBuf, args: &[&str]| {
        let status = Command::new(&program).args(args).status().unwrap_or_else(|e| panic!("{}: {e}", program.display()));
        assert!(status.success(), "{} failed", program.display());
    };
    let object = out.join("card.o");
    run(root.join("bin/nvcc"), &["-O3", "-std=c++17", "-Xcompiler", "-fPIC",
        // Machine code for compute capability 7.5 and portable code that the driver translates for later cards.
        "-gencode", "arch=compute_75,code=sm_75", "-gencode", "arch=compute_75,code=compute_75",
        "-c", "card/card.cu", "-o", object.to_str().unwrap()]);
    let library = out.join("libdsp_card_card.a");
    let _ = std::fs::remove_file(&library);
    run("ar".into(), &["crs", library.to_str().unwrap(), object.to_str().unwrap()]);
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-search=native={}", root.join("lib64").display());
    println!("cargo:rustc-link-lib=static=dsp_card_card");
    println!("cargo:rustc-link-lib=static=cudart_static");
    for library in ["stdc++", "dl", "rt", "pthread"] { println!("cargo:rustc-link-lib=dylib={library}"); }
}
