//! 构建脚本：只在交叉/原生编 Windows 目标时，把 assets/app.ico 塞进 exe 资源，
//! 资源管理器里才显示自定义图标（窗口图标另由 assets.rs 的 IconData 负责）。

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico = manifest.join("assets").join("app.ico");
    if !ico.exists() {
        println!("cargo:warning=assets/app.ico 不存在，exe 不嵌图标");
        return;
    }
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc = out.join("app_icon.rc");
    // windres 认正斜杠路径最稳，反斜杠会被当成转义开头的风险
    let ico_posix = ico.display().to_string().replace('\\', "/");
    if std::fs::write(&rc, format!("1 ICON \"{ico_posix}\"\n")).is_err() {
        println!("cargo:warning=写 app_icon.rc 失败，exe 不嵌图标");
        return;
    }
    let obj = out.join("app_icon.o");
    let tool = std::env::var("WINDRES")
        .unwrap_or_else(|_| "x86_64-w64-mingw32-windres".to_string());
    match std::process::Command::new(&tool)
        .arg(&rc)
        .arg("-O")
        .arg("coff")
        .arg("-o")
        .arg(&obj)
        .status()
    {
        Ok(st) if st.success() => println!("cargo:rustc-link-arg-bins={}", obj.display()),
        _ => println!("cargo:warning=找不到可用的 windres（{tool}），exe 不嵌图标"),
    }
}
