// Embed the Windows visual-styles manifest in the same portable executable.
fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    let manifest = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap())
        .join("app.manifest");
    println!("cargo:rustc-link-arg-bin=MacroTask=/MANIFEST:EMBED");
    println!(
        "cargo:rustc-link-arg-bin=MacroTask=/MANIFESTINPUT:{}",
        manifest.display()
    );
}
