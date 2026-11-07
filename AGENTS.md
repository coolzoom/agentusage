# AgentUsage

macOS 菜单栏 app（Tauri 2 + React/TS），显示 Codex/Claude/Cursor/Devin/Trae/CodeBuddy/WorkBuddy/Qoder 额度与重置时间。

## 命令
- 一键：`./build.sh`（交互）或 `./build.sh 1|2|3|4` = 配置环境 / 编译 / 运行 / 打包
- 安装：`npm install`
- 开发：`npm run tauri dev`（托盘图标，无 Dock）
- 打包：`npm run tauri build` → `src-tauri/target/release/bundle/macos/AgentUsage.app`
- 前端类型检查：`npx tsc --noEmit`
- Rust：`cd src-tauri && cargo test --lib && cargo clippy --all-targets`
- 真机探测：`cd src-tauri && cargo run --bin probe [codex claude cursor devin trae codebuddy workbuddy qoder]`；`AGENTUSAGE_DEBUG=1` 打印脱敏原始响应结构

## 结构
- `src-tauri/src/providers/*.rs`：每家凭据链 + 请求 + `parse()`（纯函数，带 fixture 单测）
- `src-tauri/src/secrets/`：Keychain、VS Code state.vscdb 只读、Chromium/Electron safeStorage 解密
- `src-tauri/src/model.rs`：统一 `ProviderUsage`/`UsageWindow`
- 设置：`~/Library/Application Support/com.agentusage.app/settings.json`；手动 token 存钥匙串 service `com.agentusage.app`

## 注意
- reqwest 需 `macos-system-configuration` feature 才走系统代理（本机 Clash 127.0.0.1:7897）。
- 永不打印/记录 token；不回写其他 app 的凭据文件。
- 均为非公开接口，改动时先用 probe + `AGENTUSAGE_DEBUG=1` 确认响应结构。
