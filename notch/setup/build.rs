//! Windows only has the window this uses for programs with this manifest, tests included.

fn main() {
    let folder = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg=/MANIFESTINPUT:{folder}\\app.manifest");
    println!("cargo:rerun-if-changed=app.manifest");
}
