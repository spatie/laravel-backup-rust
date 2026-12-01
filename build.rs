//! Discover every guide so its Rust examples stay checked by rustdoc.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=docs");
    let mut guides = Vec::new();
    collect_guides(
        &PathBuf::from(env::var("CARGO_MANIFEST_DIR")?).join("docs"),
        &mut guides,
    )?;
    guides.sort();
    let modules = guides
        .iter()
        .enumerate()
        .map(|(index, path)| format!("#[doc = include_str!({:?})] mod guide_{index} {{}}\n", path))
        .collect::<String>();
    fs::write(
        PathBuf::from(env::var("OUT_DIR")?).join("guide_doctests.rs"),
        modules,
    )?;
    Ok(())
}

fn collect_guides(directory: &Path, guides: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_guides(&path, guides)?;
        } else if path.extension().is_some_and(|extension| extension == "md") {
            guides.push(path);
        }
    }
    Ok(())
}
