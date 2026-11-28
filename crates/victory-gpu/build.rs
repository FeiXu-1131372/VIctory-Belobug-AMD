//! Fingerprints the shader translator, so that cached translations
//! (`src/shader_cache.rs`) last until the translator itself changes and not
//! only until the next build of anything. Also compiles the amplification
//! stage of `src/launch.rs` (`VICTORY_MESH_LAUNCH`) from `src/launch.hlsl`.

use std::path::{Path, PathBuf};

/// The PC `dxc.exe`: `VICTORY_PC_DXC`, else the newest Windows SDK's (as the
/// tests of `pipeline::host` find it).
fn dxc() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("VICTORY_PC_DXC") {
        return Some(PathBuf::from(p)).filter(|p| p.exists());
    }
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut found: Vec<PathBuf> = std::fs::read_dir(kits)
        .ok()?
        .flatten()
        .map(|e| e.path().join(r"x64\dxc.exe"))
        .filter(|p| p.exists())
        .collect();
    found.sort();
    found.pop()
}

/// `src/launch.hlsl` compiled (and signed by the SDK's `dxil.dll` beside
/// `dxc.exe`) into `OUT_DIR/launch.dxil`, which `src/launch.rs` embeds. No
/// compiled shader is kept in the tree (docs/asset-policy.md). Without a
/// `dxc.exe` the file is empty and `VICTORY_MESH_LAUNCH` stays off (the run
/// says so); a `dxc.exe` that refuses the source fails the build.
fn launch_stage(here: &Path) {
    let source = here.join("src/launch.hlsl");
    println!("cargo:rerun-if-changed={}", source.display());
    println!("cargo:rerun-if-env-changed=VICTORY_PC_DXC");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("launch.dxil");
    let Some(dxc) = dxc() else {
        println!("cargo:warning=no dxc.exe (Windows SDK, or VICTORY_PC_DXC): built without the mesh launch stage, VICTORY_MESH_LAUNCH stays off");
        std::fs::write(&out, []).expect("OUT_DIR is writable");
        return;
    };
    let status = std::process::Command::new(&dxc)
        .args(["-nologo", "-T", "as_6_6", "-E", "main", "-Fo"])
        .arg(&out)
        .arg(&source)
        .status();
    match status {
        Ok(s) if s.success() => {}
        other => panic!("{} could not compile {}: {other:?}", dxc.display(), source.display()),
    }
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn main() {
    let here = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let crates = here.join("..");
    let root = crates.join("..");
    // The translator, what it is built from, and the form entries are kept in.
    let mut all = vec![
        crates.join("victory-shader/Cargo.toml"),
        here.join("src/shader_cache.rs"),
        root.join("Cargo.lock"),
        root.join("rust-toolchain.toml"),
    ];
    let source = crates.join("victory-shader/src");
    println!("cargo:rerun-if-changed={}", source.display());
    files(&source, &mut all);
    all.sort();
    let mut hash = blake3::Hasher::new();
    for path in &all {
        println!("cargo:rerun-if-changed={}", path.display());
        // Names and line endings as they are in every checkout.
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let bytes: Vec<u8> = std::fs::read(path).unwrap_or_default().into_iter().filter(|&b| b != 13).collect();
        hash.update(name.as_bytes());
        hash.update(&(bytes.len() as u64).to_le_bytes());
        hash.update(&bytes);
    }
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-env=VICTORY_TRANSLATOR={}", hash.finalize().to_hex());
    launch_stage(&here);
}
