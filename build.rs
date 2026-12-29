use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=content");
    println!("cargo:rerun-if-changed=assets/azure-coach.ico");
    println!("cargo:rerun-if-changed=azure-coach.rc");
    embed_resource::compile("azure-coach.rc", embed_resource::NONE)
        .manifest_optional()
        .unwrap();
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let src = manifest.join("content");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    if let Some(profile_dir) = profile_dir_from_out(&out) {
        let dest = profile_dir.join("content");
        let _ = fs::remove_dir_all(&dest);
        if src.exists() {
            copy_dir(&src, &dest).expect("copy content next to the build output");
        }
    }
}

fn profile_dir_from_out(out: &Path) -> Option<PathBuf> {
    for dir in out.ancestors() {
        let name = dir.file_name()?.to_str()?;
        if name == "debug" || name == "release" {
            return Some(dir.to_path_buf());
        }
    }
    None
}

fn copy_dir(src: &Path, dest: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let to = dest.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}
