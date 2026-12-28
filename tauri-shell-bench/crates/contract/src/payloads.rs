//! 契约载荷类型（双侧共享）。
//!
//! 序列化约定：一律 `#[serde(rename_all = "camelCase")]`（`Platform` 为小写变体名）。

use serde::{Deserialize, Serialize};

/// 目标平台（serde → `"windows" | "macos" | "linux"`）。
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Windows,
    MacOS,
    Linux,
}

/// 应用信息（rename_all = camelCase）。
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub platform: Platform,
    pub os: String,
    pub packaged: bool,
}

/// ping 载荷（JSON 键 = `pong` / `receivedAt`）。
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PingResult {
    pub pong: String,
    pub received_at: u64,
}

/// 就绪命令回执（JSON 键 = `ok`；spec D2 路径①，模块 2 Task 3；Task 5 复用面预留）。
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WindowOk {
    /// 就绪信号是否送达揭示枢纽（幂等汇聚：余路 no-op 亦为 true；枢纽未挂载 false）。
    pub ok: bool,
}

/// 最大化状态载荷（JSON 键 = `maximized`；模块 2 Task 5 窗口域命令复用）。
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MaximizedState {
    pub maximized: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_result_json_keys_are_camel() {
        let v = serde_json::to_value(PingResult {
            pong: "p".into(),
            received_at: 1,
        })
        .unwrap();
        let obj = v.as_object().unwrap();
        assert_eq!(obj.len(), 2);
        assert!(obj.contains_key("pong"));
        assert!(obj.contains_key("receivedAt"));
        assert!(!obj.contains_key("received_at"));
        assert_eq!(obj.get("pong").unwrap(), "p");
        assert_eq!(obj.get("receivedAt").unwrap(), 1);
    }

    #[test]
    fn window_ok_and_maximized_state_json_keys_are_camel() {
        // 与 ping_result_json_keys_are_camel 同款：serde camelCase 键名单测（Task 3 随用随到）
        let ok = serde_json::to_value(WindowOk { ok: true }).unwrap();
        let ok_obj = ok.as_object().unwrap();
        assert_eq!(ok_obj.len(), 1);
        assert!(ok_obj.contains_key("ok"));
        assert_eq!(ok_obj.get("ok").unwrap(), true);

        let max = serde_json::to_value(MaximizedState { maximized: false }).unwrap();
        let max_obj = max.as_object().unwrap();
        assert_eq!(max_obj.len(), 1);
        assert!(max_obj.contains_key("maximized"));
        assert_eq!(max_obj.get("maximized").unwrap(), false);
    }

    #[test]
    fn platform_serializes_lowercase() {
        assert_eq!(
            serde_json::to_value(Platform::Windows).unwrap(),
            serde_json::json!("windows")
        );
        assert_eq!(
            serde_json::to_value(Platform::MacOS).unwrap(),
            serde_json::json!("macos")
        );
        assert_eq!(
            serde_json::to_value(Platform::Linux).unwrap(),
            serde_json::json!("linux")
        );
    }
}
