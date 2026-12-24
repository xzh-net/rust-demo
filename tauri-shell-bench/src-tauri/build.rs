// tauri-build：嵌入 Windows manifest（含 Microsoft.Windows.Common-Controls 6.0）。
// 缺少本文件时 comctl32 解析到 v5，muda/tauri-runtime-wry 静态导入的
// TaskDialogIndirect（v6-only）加载期报 0xC0000139（Spike-1 实测根因）。
// AppManifest 命令清单在 Task 6 按正式命令登记（三件套之①）。
fn main() {
    tauri_build::build()
}
