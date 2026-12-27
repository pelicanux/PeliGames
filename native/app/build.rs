use std::{env, fs, io::Write, path::Path, path::PathBuf};

fn main() -> std::io::Result<()> {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let public = root.join("../../public");
    let mut output = fs::File::create(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("embedded_assets.rs"),
    )?;
    writeln!(output, "pub const ASSETS: &[(&str, &[u8])] = &[")?;
    embed(&root.join("assets/shell"), Path::new(""), &mut output)?;
    embed(&public.join("addons"), Path::new("addons"), &mut output)?;
    embed(&root.join("assets/welcome"), Path::new("welcome"), &mut output)?;
    writeln!(output, "];")
}

fn embed(directory: &Path, prefix: &Path, output: &mut fs::File) -> std::io::Result<()> {
    println!("cargo:rerun-if-changed={}", directory.display());
    let mut entries = fs::read_dir(directory)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let key = prefix.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            embed(&path, &key, output)?;
        } else if matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("svg" | "png" | "jpg" | "webp")
        ) {
            writeln!(output, "    ({:?}, include_bytes!({:?})),", key, path)?;
        }
    }
    Ok(())
}
