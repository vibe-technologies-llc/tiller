#[cfg(windows)]
fn main() {
    use std::{env, fs, path::PathBuf};

    const SVG: &str = "../../packaging/tiller.svg";

    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed={SVG}");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is set by Cargo"));
    let svg = fs::read(SVG).expect("tiller.svg is readable");
    let ico_path = out_dir.join("tiller.ico");
    let rc_path = out_dir.join("tiller.rc");

    fs::write(&ico_path, ico_from_svg(&svg)).expect("tiller.ico is written");
    fs::write(&rc_path, resource_script()).expect("tiller.rc is written");
    embed_resource::compile_for(
        &rc_path,
        ["tiller"],
        embed_resource::ParamsIncludeDirs([&out_dir]),
    )
    .manifest_required()
    .expect("Windows resources compile");
}

#[cfg(windows)]
fn ico_from_svg(svg: &[u8]) -> Vec<u8> {
    use resvg::{tiny_skia, usvg};

    const SIZES: [u16; 7] = [16, 24, 32, 48, 64, 128, 256];

    let tree = usvg::Tree::from_data(svg, &usvg::Options::default(), &usvg::Resolvers::default())
        .expect("tiller.svg is valid");
    let original = tree.size();
    let mut images = Vec::with_capacity(SIZES.len());

    for size in SIZES {
        let pixels = u32::from(size);
        let mut pixmap = tiny_skia::Pixmap::new(pixels, pixels).expect("icon size is non-zero");
        let scale_x = f32::from(size) / original.width();
        let scale_y = f32::from(size) / original.height();

        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(scale_x, scale_y),
            &mut pixmap.as_mut(),
        );
        images.push((size, pixmap.encode_png().expect("icon PNG encodes")));
    }

    let count = u16::try_from(images.len()).expect("icon count fits in u16");
    let mut offset = 6 + 16 * u32::from(count);
    let mut ico = Vec::new();

    ico.extend_from_slice(&0_u16.to_le_bytes());
    ico.extend_from_slice(&1_u16.to_le_bytes());
    ico.extend_from_slice(&count.to_le_bytes());

    for (size, data) in &images {
        let dimension = if *size == 256 {
            0
        } else {
            u8::try_from(*size).expect("icon side fits in u8")
        };
        let length = u32::try_from(data.len()).expect("icon image fits in u32");

        ico.extend_from_slice(&[dimension, dimension, 0, 0]);
        ico.extend_from_slice(&1_u16.to_le_bytes());
        ico.extend_from_slice(&32_u16.to_le_bytes());
        ico.extend_from_slice(&length.to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += length;
    }

    for (_, data) in &images {
        ico.extend_from_slice(data);
    }

    ico
}

#[cfg(windows)]
fn resource_script() -> String {
    use std::env;

    let version = env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION is set");
    let major = env::var("CARGO_PKG_VERSION_MAJOR").expect("CARGO_PKG_VERSION_MAJOR is set");
    let minor = env::var("CARGO_PKG_VERSION_MINOR").expect("CARGO_PKG_VERSION_MINOR is set");
    let patch = env::var("CARGO_PKG_VERSION_PATCH").expect("CARGO_PKG_VERSION_PATCH is set");

    format!(
        "1 ICON \"tiller.ico\"\n\
         1 VERSIONINFO\n\
         FILEVERSION {major},{minor},{patch},0\n\
         PRODUCTVERSION {major},{minor},{patch},0\n\
         FILEOS 0x40004\n\
         FILETYPE 0x1\n\
         BEGIN\n\
             BLOCK \"StringFileInfo\"\n\
             BEGIN\n\
                 BLOCK \"040904B0\"\n\
                 BEGIN\n\
                     VALUE \"FileDescription\", \"Controls Klipper printers\\0\"\n\
                     VALUE \"FileVersion\", \"{version}\\0\"\n\
                     VALUE \"InternalName\", \"tiller\\0\"\n\
                     VALUE \"OriginalFilename\", \"tiller.exe\\0\"\n\
                     VALUE \"ProductName\", \"tiller\\0\"\n\
                     VALUE \"ProductVersion\", \"{version}\\0\"\n\
                 END\n\
             END\n\
             BLOCK \"VarFileInfo\"\n\
             BEGIN\n\
                 VALUE \"Translation\", 0x0409, 1200\n\
             END\n\
         END\n"
    )
}

#[cfg(not(windows))]
fn main() {}
