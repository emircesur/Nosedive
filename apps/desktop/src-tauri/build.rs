fn main() {
    // Without this setting the speech library may use instructions other PCs do not have.
    let whisper = std::env::var_os("CARGO_FEATURE_WHISPER").is_some();
    if whisper && std::env::var("GGML_NATIVE").as_deref() != Ok("OFF") {
        panic!("Build from the repository folder, so that .cargo/config.toml applies.");
    }
    tauri_build::build()
}
