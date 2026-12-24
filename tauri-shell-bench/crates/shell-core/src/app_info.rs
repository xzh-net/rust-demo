//! `app_info` 壳命令（spec §3）：经统一入口 `invoke("app", "app_info", ...)`。

use shellbench_contract::{AppInfo, FrontendError, Platform};

use crate::invoke::invoke;

/// 应用信息（spec §3）。
// 设计注（Task 7 评审 Minor4：rationale 不进生成物文档——本段降为普通注释，`///` 只留功能性文档）：
// 简报写的 `app: tauri::AppHandle` 在 tauri 2 默认展开为 `AppHandle<Wry>`，
// 与简报指定的 `tauri::test::mock_builder()` 测试配方（产出 `AppHandle<MockRuntime>`）
// 不相容；此处最小泛化为 `AppHandle<R>`，Wry 用法下与冻结签名逐字等价。
#[tauri::command]
pub fn app_info<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<AppInfo, FrontendError> {
    invoke("app", "app_info", || {
        // product_name 缺省（None/空串）回退 "ShellBench"（mock 上下文 product_name 为 None）
        let name = app
            .config()
            .product_name
            .clone()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "ShellBench".to_string());
        let os_type = node_os_type();
        let arch = node_arch();
        let release = os_info::get().version().to_string();
        Ok(AppInfo {
            name,
            version: app.package_info().version.to_string(),
            platform: platform(),
            os: format!("{os_type} {arch} {release}"),
            // spec §3：packaged = Electron `app.isPackaged` 语义（真实打包态，不特判）。
            // 简报 Step 3 的 `app.env().packaged` 在 tauri 2.13.1 不存在（`tauri::Env`
            // 仅 appimage/appdir/args_os），改用打包器二进制打标的 bundle_type：
            // 未打包（dev / cargo test / 未打包 e2e）→ None → false。
            packaged: tauri::utils::platform::bundle_type().is_some(),
        })
    })
}

/// 目标平台（spec §3，serde 小写）。
/// T12：仅声明 Windows 支持，macos/linux 为结构预留；其余目标不声称支持。
fn platform() -> Platform {
    if cfg!(target_os = "windows") {
        Platform::Windows
    } else if cfg!(target_os = "macos") {
        Platform::MacOS
    } else {
        Platform::Linux
    }
}

/// node `os.type()` 语义（B7 裁定）：windows→Windows_NT / macos→Darwin / linux→Linux。
/// T12：仅声明上述三平台，其余目标不声称支持（兜底回原始串，spec §3 未冻结该段）。
fn node_os_type() -> &'static str {
    match std::env::consts::OS {
        "windows" => "Windows_NT",
        "macos" => "Darwin",
        "linux" => "Linux",
        other => other,
    }
}

/// node `os.arch()` 语义（B7 裁定，spec §3 冻结示例 `x64`）：
/// x86_64→x64、aarch64→arm64。
/// T12：仅声明上述两架构，其余目标不声称支持（兜底回原始串）。
fn node_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::test::{mock_builder, mock_context, noop_assets};

    #[test]
    fn app_info_fields_match_spec() {
        // 直调 fn 不经 ACL 管线，noop 上下文可用（简报预审裁定）
        let app = mock_builder()
            .build(mock_context(noop_assets()))
            .expect("mock app 构建成功");
        let info = app_info(app.handle().clone()).expect("app_info 成功");

        assert_eq!(info.name, "ShellBench");
        assert!(!info.packaged);
        // spec §3 冻结示例（B7 裁定）：os 前缀 "Windows_NT x64 "（node os.arch() 语义），
        // release 段不锁值
        #[cfg(windows)]
        {
            assert!(matches!(info.platform, Platform::Windows));
            assert!(
                info.os.starts_with("Windows_NT x64 "),
                "os 以 `Windows_NT x64 ` 开头：{}",
                info.os
            );
        }
    }
}
