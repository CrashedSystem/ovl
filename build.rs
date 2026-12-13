//! MSVC 링크 단계에서 comctl32 v6 매니페스트를 실행 파일에 심는다.
//! 매니페스트가 없으면 EDIT/COMBOBOX/BUTTON이 Windows 95 클래식으로 그려진다.

fn main() {
    println!("cargo:rerun-if-changed=app.manifest");

    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env != "msvc" {
        return;
    }

    let manifest = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default())
        .join("app.manifest");
    let manifest = manifest.to_string_lossy().replace('/', "\\");

    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{manifest}");
}
