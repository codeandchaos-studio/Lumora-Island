use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let workspace_root = manifest_dir.parent().unwrap().parent().unwrap();

    let stage_dir = env::var("LUMORA_STAGE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| workspace_root.join("dist").join("stage"));

    let overlay_path = stage_dir.join("lumora-overlay.exe");
    let control_path = stage_dir.join("lumora-control.exe");
    let ico_path = workspace_root.join("assets").join("brand").join("lumora.ico");

    println!("cargo:rerun-if-env-changed=LUMORA_STAGE_DIR");
    println!("cargo:rerun-if-changed={}", overlay_path.display());
    println!("cargo:rerun-if-changed={}", control_path.display());

    let overlay_expr = if overlay_path.exists() {
        format!(
            "Some(include_bytes!(r#\"{}\"#))",
            overlay_path.display()
        )
    } else {
        "None".to_string()
    };

    let control_expr = if control_path.exists() {
        format!(
            "Some(include_bytes!(r#\"{}\"#))",
            control_path.display()
        )
    } else {
        "None".to_string()
    };

    let ico_expr = if ico_path.exists() {
        format!("Some(include_bytes!(r#\"{}\"#))", ico_path.display())
    } else {
        "None".to_string()
    };

    let payload_module = format!(
        "pub const EMBEDDED_OVERLAY: Option<&'static [u8]> = {overlay_expr};\n\
         pub const EMBEDDED_CONTROL: Option<&'static [u8]> = {control_expr};\n\
         pub const EMBEDDED_ICO: Option<&'static [u8]> = {ico_expr};\n"
    );

    fs::write(out_dir.join("payloads.rs"), payload_module).expect("Failed writing payloads.rs");
}
