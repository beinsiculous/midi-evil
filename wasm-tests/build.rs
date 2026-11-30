//! Records the compiler that built the tests: the render's hash is asserted only under the
//! compiler that recorded it, since a target's mathematics comes with its standard library.

fn main() {
    let compiler = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_owned());
    let output = std::process::Command::new(compiler)
        .arg("--version")
        .output()
        .expect("the compiler reports its version");
    let version = String::from_utf8(output.stdout).expect("the compiler's version is text");
    println!(
        "cargo:rustc-env=WASM_TESTS_RUSTC_VERSION={}",
        version.trim()
    );
    println!("cargo:rerun-if-changed=build.rs");
}
