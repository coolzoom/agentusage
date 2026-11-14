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
- `src-tauri/src/watchdog/`：会话监工。`types::Watcher` trait（scan→WatchedSession + nudge），`mod.rs` WatchEngine 每 `monitor.interval_secs` tick，检出 Stalled/Stopped → 通知 + `nudge_delay_secs` 宽限后注入 `monitor.nudge_text`（上限 `max_nudges` + `cooldown_minutes`）
  - 检测信号：claude=`~/.claude/projects/**/*.jsonl` 末条记录类型；codex=`~/.codex/sessions/**/rollout-*.jsonl` 末个 task_started 无 task_complete；devin=`~/Library/Application Support/Devin/User/acp-messages/*.db` 末条 message kind（tool_call/agent_thought/plan/user_message=未完成）；cursor=conversation-search.db updated_at + worker pid；workbuddy=进程存活
  - 注入：devin=`devin acp` JSON-RPC（initialize→authenticate{devin-browser}→session/list 按 title 匹配→session/load（锁定时 session/close{force} 接管重试）→session/prompt；`devin -r -p` 不可用——`auth login` 只存 session-token，`-p` 需要 windsurf api_key 恒报 Login canceled）；claude=`claude -r <id> -p`；codex=`codex exec resume <id> --json`；cursor/workbuddy=AX 模拟按键（`inject::ax_keystroke`，需辅助功能权限）
  - `detect::find_bin` 解析 CLI（app bundle PATH 极小）；probe：`cargo run --bin probe watch [agent]`
- 设置：`~/Library/Application Support/com.agentusage.app/settings.json`；手动 token 存钥匙串 service `com.agentusage.app`

## 注意
- reqwest 需 `macos-system-configuration` feature 才走系统代理（本机 Clash 127.0.0.1:7897）。
- 永不打印/记录 token；不回写其他 app 的凭据文件。
- 均为非公开接口，改动时先用 probe + `AGENTUSAGE_DEBUG=1` 确认响应结构。
