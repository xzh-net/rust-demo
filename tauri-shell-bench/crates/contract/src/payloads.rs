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
