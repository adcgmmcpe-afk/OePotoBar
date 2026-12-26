//! Gives the Windows client the 8 MiB main-thread stack macOS and Linux provide by default, and
//! embeds the icon that Explorer, shortcuts and the taskbar read from the executable.

use std::path::{Path, PathBuf};

const ICON: &str = "../assets/branding/icon.ico";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON}");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
        let icon = std::fs::read(Path::new(ICON)).expect("read the application icon");
        let output = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("icon.res");
        std::fs::write(&output, icon_resource(&icon)).expect("write the icon resource");
        println!("cargo:rustc-link-arg-bins={}", output.display());
    }
}

/// Converts an `.ico` file into the compiled resource (`.res`) the MSVC linker embeds: each image
/// as an `RT_ICON`, then the `RT_GROUP_ICON` directory that names them.
fn icon_resource(ico: &[u8]) -> Vec<u8> {
    const RT_ICON: u16 = 3;
    const RT_GROUP_ICON: u16 = 14;
    let word = |at: usize| usize::from(u16::from_le_bytes([ico[at], ico[at + 1]]));
    let long = |at: usize| word(at) | word(at + 2) << 16;
    let mut resource = Vec::new();
    // An empty entry marks the 32-bit resource format.
    append(&mut resource, 0, 0, &[]);
    let mut group = ico[..6].to_vec();
    for index in 0..word(4) {
        let entry = 6 + index * 16;
        let id = u16::try_from(index + 1).expect("icon image count");
        let (size, offset) = (long(entry + 8), long(entry + 12));
        append(&mut resource, RT_ICON, id, &ico[offset..offset + size]);
        // The directory entry replaces the file offset with the image's resource id.
        group.extend_from_slice(&ico[entry..entry + 12]);
        group.extend_from_slice(&id.to_le_bytes());
    }
    append(&mut resource, RT_GROUP_ICON, 1, &group);
    resource
}

/// Appends one resource with ordinal type and name, padded to the format's 4-byte alignment.
fn append(resource: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    const HEADER_SIZE: u32 = 32;
    let size = u32::try_from(data.len()).expect("icon image size");
    resource.extend_from_slice(&size.to_le_bytes());
    resource.extend_from_slice(&HEADER_SIZE.to_le_bytes());
    for value in [0xffff, kind, 0xffff, id] {
        resource.extend_from_slice(&value.to_le_bytes());
    }
    // Data version, memory flags, language, version and characteristics are all unused.
    resource.extend_from_slice(&[0; 16]);
    resource.extend_from_slice(data);
    resource.resize(resource.len().next_multiple_of(4), 0);
}
