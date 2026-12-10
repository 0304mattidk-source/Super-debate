use std::{
    env, fs,
    path::PathBuf,
};

fn main() {
    const ICON_RELATIVE: &str = "../../assets/super-debate.png";
    println!("cargo:rerun-if-changed={ICON_RELATIVE}");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(
        env::var_os("CARGO_MANIFEST_DIR").expect("Cargo sets CARGO_MANIFEST_DIR"),
    );
    let png_path = manifest_dir.join(ICON_RELATIVE);
    let rgba = image::open(&png_path)
        .expect("Super Debate PNG logo must be readable")
        .to_rgba8();
    let (width, height) = rgba.dimensions();

    let icon_bytes = make_classic_ico(width, height, rgba.as_raw());
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    let icon_path = out_dir.join("super-debate.ico");
    fs::write(&icon_path, icon_bytes).expect("Could not write generated Windows icon");

    let icon_path = icon_path
        .to_str()
        .expect("Generated icon path must be valid UTF-8");
    let mut resource = winres::WindowsResource::new();
    resource.set_icon(icon_path);
    resource
        .compile()
        .expect("Could not embed Super Debate icon into the Windows executable");
}

fn make_classic_ico(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    assert!(width > 0 && height > 0, "Icon dimensions must be non-zero");
    assert!(width <= 256 && height <= 256, "Icon dimensions cannot exceed 256 pixels");
    assert_eq!(
        rgba.len(),
        (width * height * 4) as usize,
        "RGBA buffer length must match icon dimensions"
    );

    let width_usize = width as usize;
    let height_usize = height as usize;
    let xor_row_bytes = width_usize * 4;
    let xor_size = xor_row_bytes * height_usize;
    let mask_row_bytes = width_usize.div_ceil(32) * 4;
    let mask_size = mask_row_bytes * height_usize;
    let dib_size = 40 + xor_size + mask_size;

    let mut icon = Vec::with_capacity(22 + dib_size);

    push_u16(&mut icon, 0);
    push_u16(&mut icon, 1);
    push_u16(&mut icon, 1);

    icon.push(if width == 256 { 0 } else { width as u8 });
    icon.push(if height == 256 { 0 } else { height as u8 });
    icon.push(0);
    icon.push(0);
    push_u16(&mut icon, 1);
    push_u16(&mut icon, 32);
    push_u32(&mut icon, dib_size as u32);
    push_u32(&mut icon, 22);

    push_u32(&mut icon, 40);
    push_i32(&mut icon, width as i32);
    push_i32(&mut icon, (height * 2) as i32);
    push_u16(&mut icon, 1);
    push_u16(&mut icon, 32);
    push_u32(&mut icon, 0);
    push_u32(&mut icon, (xor_size + mask_size) as u32);
    push_i32(&mut icon, 0);
    push_i32(&mut icon, 0);
    push_u32(&mut icon, 0);
    push_u32(&mut icon, 0);

    for y in (0..height_usize).rev() {
        for x in 0..width_usize {
            let offset = (y * width_usize + x) * 4;
            let red = rgba[offset];
            let green = rgba[offset + 1];
            let blue = rgba[offset + 2];
            let alpha = rgba[offset + 3];
            icon.extend_from_slice(&[blue, green, red, alpha]);
        }
    }

    for y in (0..height_usize).rev() {
        let row_start = icon.len();
        icon.resize(row_start + mask_row_bytes, 0);
        for x in 0..width_usize {
            let alpha = rgba[(y * width_usize + x) * 4 + 3];
            if alpha == 0 {
                icon[row_start + (x / 8)] |= 0x80 >> (x % 8);
            }
        }
    }

    icon
}

fn push_u16(target: &mut Vec<u8>, value: u16) {
    target.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(target: &mut Vec<u8>, value: u32) {
    target.extend_from_slice(&value.to_le_bytes());
}

fn push_i32(target: &mut Vec<u8>, value: i32) {
    target.extend_from_slice(&value.to_le_bytes());
}
