fn main() {
    println!("cargo:rerun-if-env-changed=OHMYC_TIMELINE_BUNDLE");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    for file in ["timeline.json", "timeline.json.sig", "timeline.files"] {
        if let Some(root) = std::env::var_os("OHMYC_TIMELINE_BUNDLE") {
            let path = std::path::PathBuf::from(root).join(file);
            println!("cargo:rerun-if-changed={}", path.display());
            std::fs::copy(path, out.join(file)).expect("missing signed Timeline bundle");
        } else {
            std::fs::write(out.join(file), []).unwrap();
        }
    }
    tauri_build::build()
}
