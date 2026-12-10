use std::{env, path::PathBuf};

fn main() {
    let icon_relative = "../../assets/super-debate.ico";
    println!("cargo:rerun-if-changed={icon_relative}");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(
        env::var_os("CARGO_MANIFEST_DIR").expect("Cargo sets CARGO_MANIFEST_DIR"),
    );
    let icon_path = manifest_dir
        .join(icon_relative)
        .canonicalize()
        .expect("Super Debate Windows icon must exist");
    let icon_path = icon_path
        .to_str()
        .expect("Windows icon path must be valid UTF-8");

    let mut resource = winres::WindowsResource::new();
    resource.set_icon(icon_path);
    resource
        .compile()
        .expect("Could not embed Super Debate icon into the Windows executable");
}
