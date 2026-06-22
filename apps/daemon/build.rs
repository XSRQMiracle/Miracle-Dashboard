use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("static");
    let web_dist = manifest_dir.join("../../web/dist");
    let fallback = manifest_dir.join("static-fallback");

    println!("cargo:rerun-if-changed={}", fallback.display());
    println!("cargo:rerun-if-changed={}", web_dist.display());

    if out_dir.exists() {
        fs::remove_dir_all(&out_dir).expect("remove old embedded static output");
    }
    fs::create_dir_all(&out_dir).expect("create embedded static output");

    let source = if web_dist.join("index.html").exists() {
        web_dist
    } else {
        fallback
    };

    copy_dir(&source, &out_dir).expect("copy embedded static assets");
}

fn copy_dir(source: &Path, destination: &Path) -> std::io::Result<()> {
    for entry in walkdir::WalkDir::new(source) {
        let entry = entry?;
        let relative = entry
            .path()
            .strip_prefix(source)
            .expect("strip source prefix");
        let target = destination.join(relative);

        if entry.file_type().is_dir() {
            fs::create_dir_all(&target)?;
        } else {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(entry.path(), target)?;
        }
    }

    Ok(())
}
