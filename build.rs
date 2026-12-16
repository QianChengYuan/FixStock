fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rustc-link-arg=/STACK:8388608");
        println!("cargo:rerun-if-changed=assets/icon.ico");
        let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("缺少 OUT_DIR"));
        let manifest_dir =
            std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("缺少 CARGO_MANIFEST_DIR"));
        let icon = manifest_dir.join("assets").join("icon.ico");
        let icon = icon.display().to_string().replace('\\', "/");
        let rc_path = out_dir.join("fixstock.rc");
        // 资源编号必须为 1：gpui Windows 平台按 MAKEINTRESOURCEW(1) 加载窗口图标
        std::fs::write(&rc_path, format!("1 ICON \"{}\"\n", icon))
            .expect("写入图标资源脚本失败");
        embed_resource::compile(&rc_path, embed_resource::NONE)
            .manifest_optional()
            .expect("嵌入 Windows 图标资源失败");
    }
}
