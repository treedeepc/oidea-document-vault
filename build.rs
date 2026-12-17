fn main() {
    println!("cargo:rerun-if-changed=generators/vault.toml");
    let t: toml::Table = include_str!("generators/vault.toml").parse().unwrap();
    let files: Vec<_> = t["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["path"].as_str().unwrap(), f["content"].as_str().unwrap()))
        .collect();
    std::fs::write(
        std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("files.rs"),
        format!("&{files:?}"),
    )
    .unwrap();
}
