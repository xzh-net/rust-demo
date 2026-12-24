// Windows manifest 嵌入（含 Microsoft.Windows.Common-Controls 6.0）。
// 根因同 src-tauri/build.rs 注释的 Spike-1：muda / tauri-runtime-wry 静态导入
// comctl32 v6-only 的 TaskDialogIndirect，加载器需 manifest 声明 Common-Controls 6.0
// 依赖，否则解析到 v5.82 → 测试二进制加载期 0xC0000139。
// 用 compile_for_everything：单元测试 harness 一并嵌入（compile() 只覆盖 bins）。
// manifest 内容与 tauri-build 的 windows-app-manifest.xml 一致。

const MANIFEST: &str = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity
        type="win32"
        name="Microsoft.Windows.Common-Controls"
        version="6.0.0.0"
        processorArchitecture="*"
        publicKeyToken="6595b64144ccf1df"
        language="*"
      />
    </dependentAssembly>
  </dependency>
</assembly>"#;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = tauri_winres::WindowsResource::new();
        res.set_manifest(MANIFEST);
        res.compile_for_everything()
            .expect("Windows manifest 嵌入失败");
    }
}
