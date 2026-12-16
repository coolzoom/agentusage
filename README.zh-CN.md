<div align="center">

# AgentUsage

### 你的 AI 编程军团：额度大管家、24 小时赛博监工，兼职 3D 职场鞭策剧场

[English](./README.md) · **简体中文**

[![macOS](https://img.shields.io/badge/macOS-11.0%2B-000000?logo=apple&logoColor=white)](#快速开始)
[![Tauri 2](https://img.shields.io/badge/Tauri-2.x-24C8DB?logo=tauri&logoColor=white)](#项目架构)
[![Rust](https://img.shields.io/badge/Rust-2021-DEA584?logo=rust&logoColor=black)](#项目架构)
[![React 19](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)](#项目架构)
[![Three.js](https://img.shields.io/badge/Three.js-3D%20小人天团-000000?logo=threedotjs&logoColor=white)](#3-全屏-3d-鞭策剧场--职场-pua-沉浸式解压)
[![支持 9 家 Agent](https://img.shields.io/badge/AI%20Agents-已接入%209%20家-10A37F)](#支持的-ai-agent-全家桶)

<br/>

<img src="./docs/images/hero-banner.jpg" alt="AgentUsage 3D 小人天团与用量光环，其中一位摸鱼打哈欠被聚光灯抓包" width="90%" />

*五个赛博牛马在埋头苦干，中间那位居然带薪伸懒腰打哈欠。现在 30 秒内就能把你抓个现行。*

</div>

---

## 为什么会诞生这么离谱又实用的东西？

当代 AI 编程玩家的日常，往往是同时供着七八位“赛博祖宗”：**ChatGPT Codex、Claude、Cursor、Devin、Trae、CodeBuddy、WorkBuddy、Qoder、Antigravity**……然后每天被两大世纪难题折磨：

1. **额度罗生门：** 每一家的重置机制都活在各自的平行宇宙——有的按 5 小时滚动冷却，有的按日/按周/按自然月，有的按 Stripe 计费周期，还有按资源包、Credits 余额和超额美元算的。每次代码改到一半突然撞墙，才想起忘记看额度。
2. **赛博静默摸鱼：** 兴冲冲把一个大需求交给 Agent，转身去冲杯咖啡；25 分钟后回来一看，好家伙，它 24 分钟前就在某个 `tool_use` 里“灵魂出窍”原地卡死了——Token 一点没省，情绪价值扣到负数。

**AgentUsage** 是一款轻量级原生 macOS 菜单栏应用（Tauri 2 + Rust + React + Three.js）：帮你**一屏盯紧 9 家 AI 额度与重置倒计时**、**后台自动巡检卡死会话并注入续命**，并且——当你决定亲自下场整顿职场时，还能一键召唤**全屏 3D 鞭策剧场**，在全员围观狂笑声中把它抽醒干活！

---

## 核心功能

### 1. 菜单栏额度面板 & 桌面常驻 3D 小人天团

<div align="center">
  <img src="./docs/images/usage-monitor.png" alt="AgentUsage 实机 macOS 菜单栏用量监控界面截图（账户已打码）" width="76%" />
  <br/>
  <sub><em>实机用量监控界面（可拖拽加宽为双列视图，账户信息已打码）：8 家 Agent 原生重置周期、进度条与倒计时一屏看全。</em></sub>
</div>

- **9 家额度一网打尽：** 自动只读提取本地客户端登录态、官方 `agy` CLI 额度、macOS 钥匙串、VS Code `state.vscdb` 与主流浏览器加密 Cookie（绝不回写任何第三方应用文件），也可在设置里手动粘贴凭据存入系统钥匙串。
- **按各家原生规则展示：** 完整还原 5 小时会话窗口、日/周/月额度、计费周期、一次性资源包、超额美元与 Credits 余额，附带实时重置/到期倒计时与三级告警色（绿 → 橙 `≥ 80%` → 红 `≥ 95%`），菜单栏直接显示最高用量百分比。
- **桌面置顶 3D 悬浮小人条：** 整行由单个轻量化 Three.js WebGL 画布驱动（限帧 24 FPS，收起或隐藏自动暂停省电），把你启用的所有 Agent 变成一排呆萌的卡通 3D 小人：
  - 每个小人的脑袋贴着从 `/Applications/*.app` 自动提取的**真实 App 图标**。
  - 头顶环绕多层 **SVG 用量光环**，鼠标悬停即可查看精确百分比与重置倒计时。
  - 正常干活时，乖巧地呼吸摇摆。
  - 一旦被监工发现停工摸鱼，立刻切换为**垂头丧气 + 每 5 秒高举双手伸懒腰打哈欠**的欠揍姿势，并顶上红色通缉角标！
- **丝滑桌面交互：**

| 在悬浮小人条上的操作 | 触发效果 |
| :--- | :--- |
| **左键点击某个小人** | 召唤全屏 3D 鞭策剧场（灵魂拷问 → 动刑 → 后台真催促！） |
| **按住拖动** | 跨显示器自由摆放（自动记住位置） |
| **右键点击** | 弹出 / 收起详细额度面板、监工面板与排行榜 |
| **点击左侧 `‹` / `›` 胶囊** | 一键收纳为迷你红绿灯状态圆点，绝不挡代码 |

---

### 2. 24 小时赛博监工 —— 拒绝「假装在思考」

<div align="center">
  <img src="./docs/images/watchdog-dashboard.jpg" alt="赛博监工雷达巡检代码窗口并当场抓包打瞌睡的小人" width="88%" />
</div>

不同于粗暴看 CPU 占用的伪监控，AgentUsage 直接解析各家 Agent 的本地会话产物，精准区分**「正常聊完了」**还是**「活没干完就卡死/闪退了」**：

| Agent | 摸鱼检测信号 | 自动催促（续命）方式 | 默认策略 |
| :--- | :--- | :--- | :---: |
| **Devin** | 监控 `~/Library/Application Support/Devin/User/acp-messages/*.db` 及 WAL 更新时间；末条消息为 `tool_call` / `agent_thought` / `plan` / `user_message` 即判定未完工 | 无头 `devin acp` JSON-RPC 协议（`initialize` → `authenticate` → `session/list` → `session/load`，若会话被桌面端锁住还会自动 `session/close{force}` 强行接管后 `session/prompt`！） | 支持自动催促 |
| **Claude Code** | `~/.claude/projects/**/*.jsonl`（跳过 `subagents/`）末条记录处于回合未结束状态 + `claude` 进程存活检查 | 无头 CLI `claude -r <id> -p "<催促文本>"` | 支持自动催促 |
| **Codex** | `~/.codex/sessions/**/rollout-*.jsonl` 末个 `task_started` 缺少对应的 `task_complete` / `turn_aborted` + 进程检查 | 无头 CLI `codex exec resume <id> "<催促文本>" --json` | 支持自动催促 |
| **Cursor** | `conversation-search.db` 的 `updated_at` + `cursor-agent-worker` 进程 PID 存活 | macOS 辅助功能模拟按键注入（`osascript`） | 实验性（默认仅通知） |
| **WorkBuddy** | 应用进程存活 + App Support 目录活跃度 | macOS 辅助功能模拟按键注入（`osascript`） | 实验性（默认仅通知） |

**防暴走安全阀：**
- 支持自定义扫描间隔（默认 `30s`）、停更判定阈值（默认 `3 分钟`）与宽限倒计时（默认 `60s`）；检出异常时先弹 macOS 原生通知，宽限期内可随时点**「取消」**。
- 催促文本可自定义（默认 `"continue"`）。
- 单会话内置最多催促次数（默认 `3 次`）与冷却时间（默认 `10 分钟`），彻底防止死循环烧干额度。

---

### 3. 全屏 3D 鞭策剧场 —— 职场 PUA 沉浸式解压

<div align="center">
  <img src="./docs/images/whip-stage.jpg" alt="全屏 3D 鞭策舞台：聚光灯下的委屈小人、飞舞的皮鞭与巨掌、两旁捧腹狂笑的 AI 同事" width="88%" />
</div>

当某个 Agent 把你气到血压飙升时，直接左键点它的小人，**全屏透明 Three.js 剧场**瞬间铺满当前显示器：

1. **聚光灯处刑位：** 被点名的 Agent 被拉到舞台正中央放大 **1.7 倍**、头顶打上剧场追光，一脸无辜地摊手歪头问你：
   > **「为什么打我？」**
2. **宣读罪状**（鼠标点击或直接按键盘 `1`–`4`；按 `Esc` 或点空白处「算了」高抬贵手）：
   - `1. 偷懒` —— 摸鱼打哈欠被当场抓包
   - `2. 中断` —— 写到一半突然断片装死
   - `3. 太傻` —— 编造不存在的 API 还自信满满
   - `4. 犯错` —— 把编译改挂了还祝你编码愉快
3. **自选刑具**（在「设置 → 鞭策动作」切换）：
   - **抽鞭子 (`whip`)**：程序化生成 3D `CatmullRomCurve3` 皮鞭凌空抽响两下，目标惨叫跳脚全身泛红。
   - **巴掌打脸 (`slap`)**：一只巨大的 3D 卡通巴掌呼啸扇来，脸颊当场留下一块醒目红印。
   - **打屁股 (`spank`)**：目标丝滑转身 180° 弯腰撅起，连挨两巴掌后捂着红屁股原地蹦跶。
   - **随机 (`random`)**：职场盲盒，主打一个出其不意！
4. **全员社死现场：** 伴随**全屏震动**、**打击白闪**、硕大的漫画字 **`啪！`** 与受害者的 **`呜呜…`** 气泡——**站在舞台两侧围观的其他 AI 同事会瞬间笑到前仰后合、双手捂肚上下弹跳**，头顶疯狂飘出 *「哈哈哈」「噗哈哈」「笑死」「hhh」*！
5. **解压与干活两不误：** 动画播放的同时，Rust 后端并发向该 Agent 所有卡住的会话注入催促指令，播完直接在气泡和悬浮条上闪现真实战报（`鞭策N` / `在干活` / `未监工` / `失败N`）。

```mermaid
flowchart LR
    A["😴 Agent 干活到一半卡死"] --> B["👁️ 监工雷达抓包<br/>(3D 小人打哈欠 + 红点角标)"]
    B -->|自动模式| C["⏱️ 宽限倒计时<br/>(macOS 通知，随时可取消)"]
    B -->|手动左键开打| D["🔦 全屏 3D 鞭策剧场<br/>「为什么打我？」"]
    D -->|"选罪名 1-4<br/>(Esc 可饶它一命)"| E["💥 抽鞭子 / 打脸 / 打屁股<br/>+ 其他 AI 围观狂笑「哈哈哈」"]
    C --> F["⚡ 无头 CLI / ACP / AX<br/>并发注入 continue"]
    E --> F
    F -->|"确有停工会话被催醒"| G["🏆 记入挨打排行榜<br/>(whips.jsonl)"]
    F -->|"人家其实在老实干活"| H["😌 纯物理出气<br/>(绝不记黑账)"]
```

---

### 4. 🏆 挨打排行榜 —— 谁才是年度最欠抽员工？

<div align="center">
  <img src="./docs/images/hall-of-shame.jpg" alt="3D 挨打排行榜领奖台：头顶冰袋脸颊通红的冠军手捧奖杯，亚军季军冷汗直流" width="88%" />
</div>

点击面板顶部工具栏的 **🏆** 按钮，即可查看谁是你电脑里的“挨打大户”：

- **多周期统计：** 支持按 **今天 / 7 天 / 全部** 一键切换榜单。
- **荣誉（耻辱）墙：** 🥇🥈🥉 冠亚季军排位、挨打次数进度条、按**罪名**（偷懒/中断/太傻/犯错）与**动作**（抽鞭子/打脸/打屁股）分类统计小标签。
- **案底流水：** 展示最近 50 条精确到分钟的挨打记录（存放在 `whips.jsonl`），支持二次确认后一键清空。
- **《赛博劳动法》公平条款：** 只有**手动鞭策且确实成功催促了停工会话**时才会记入排行榜！如果某个 Agent 其实正在老实干活，你依然可以点它播放动画泄愤，但系统绝不冤枉好员工、绝不给它记黑账。

---

## 支持的 AI Agent 全家桶

| Agent | 自动凭据读取链（全只读） | 展示的额度与重置维度 | 会话监工 |
| :--- | :--- | :--- | :---: |
| **ChatGPT Codex** | `~/.codex/auth.json`（兼容 `CODEX_HOME`） | 5 小时 / 每日 / 每周 / 每月限额、附加特性限额、Credits 余额 | ✅ CLI 续跑 |
| **Claude** | Claude Code OAuth（钥匙串 / `~/.claude/.credentials.json`）→ 浏览器 Cookie（`claude.ai`）→ `Claude.app` Cookie → 手动 Cookie / `sessionKey` | 5 小时会话、每周（全模型 / Opus / Sonnet / OAuth）、月度额外美元用量 | ✅ CLI 续跑 |
| **Cursor** | `Cursor.app` `state.vscdb`（Electron `safeStorage` 解密）→ 浏览器 Cookie（`cursor.com`）→ 手动 Cookie | 套餐总用量 %、API 模型美元额度（含赠送备注）、Auto/Composer %、个人/团队按需美元、旧版月度高级请求 | 🧪 辅助功能键入 |
| **Devin** | `Devin.app` / `Windsurf.app` `state.vscdb`（断网时自动解码本地 protobuf 缓存兜底！） | 每日额度 %、每周额度 %、Prompt Credits、超额美元 | ✅ ACP JSON-RPC |
| **Trae** | 浏览器 Cookie（`trae.cn` / `trae.ai`，支持自动/国内/海外切换）→ 手动 `Cloud-IDE-JWT` → 本地缓存套餐 | 月度订阅、一次性资源包、总 Credits | — |
| **CodeBuddy** | 各 IDE `SecretStorage`（CodeBuddy / VS Code / Cursor / Trae 等）→ 浏览器 Cookie（`workbuddy.cn` / `codebuddy.cn`）→ 手动 Bearer Token | 周期重置（日/周/月）额度 + 同名赠送包智能合并与最早到期提醒 | — |
| **WorkBuddy** | 与 CodeBuddy 通用腾讯账号 Bearer Token + 读取本地 `~/.workbuddy/workbuddy.db` | 账号全量资源包 + 本机今日 / 本月本地消耗统计 | 🧪 辅助功能键入 |
| **Qoder** | 自动探测国内/国际版（`~/.qoder-cn` / `~/.qoder`）+ 浏览器 Cookie（`qoder.com` / `qoder.com.cn`）→ 手动 Cookie | 月度套餐额度 + 一次性资源包（最早到期） | — |
| **Antigravity** | 官方 `agy usage --json` CLI（优先 `~/.gemini/bin/agy`、`PATH` 等，需 `>= 1.5.22`） | 分模型组（Gemini / Claude & GPT）5 小时与每周额度及重置倒计时 | — |

> **自动读取 Cookie 支持的浏览器：** Google Chrome、Microsoft Edge、Brave、Arc（自动遍历 `Default` 及所有 `Profile *`）。

---

## 快速开始

### 运行环境要求

- **macOS 11.0+**（Apple Silicon / Intel 均可）
- **Xcode Command Line Tools**、**Rust** 与 **Node.js ≥ 20**（运行 `./build.sh 1` 可自动检测并引导安装）

### 一键脚本（推荐）

```bash
git clone https://github.com/coolzoom/agentusage.git
cd agentusage

# 交互式菜单（1 配置环境 / 2 编译测试 / 3 开发运行 / 4 打包 .app）
./build.sh

# 也可以直接传参执行：
./build.sh 1   # 检查/安装 Xcode CLT、Rust、Node 及前后端依赖
./build.sh 2   # 前端类型检查与构建 + Rust 编译与单元测试
./build.sh 3   # 开发模式启动（菜单栏图标 + 桌面 3D 小人，无 Dock 图标）
./build.sh 4   # 打包正式版 AgentUsage.app（可选自动安装到 /Applications 并启动）
```

### 手动命令

```bash
npm install
npm run tauri dev      # 开发模式运行
npm run tauri build    # 打包产物：src-tauri/target/release/bundle/macos/AgentUsage.app
```

### macOS 权限说明

- **钥匙串授权（首次运行）：** 自动读取浏览器加密 Cookie 或 IDE `SecretStorage`（如 `Chrome Safe Storage`、`Cursor Safe Storage`、`Claude Code-credentials`）时，系统会弹出钥匙串授权框，建议选择**「始终允许」**，之后后台静默刷新不再打扰。
- **辅助功能权限（可选）：** 仅在开启 **Cursor / WorkBuddy** 模拟按键催促时需要（`系统设置 → 隐私与安全性 → 辅助功能`）。**Devin、Claude Code、Codex** 全部走无头 CLI/ACP，无需任何辅助功能权限。

---

## CLI 真机探测与调试

内置 `probe` 命令行工具，不启动桌面窗口也能直接排查各家额度接口与监工检测状态：

```bash
cd src-tauri

# 探测全部（或指定）Provider 的标准化用量输出（不含任何 Token）
cargo run --bin probe
cargo run --bin probe claude codex cursor

# 开启脱敏调试日志，打印原始响应 JSON 结构（超过 48 字符的字符串自动打码）
AGENTUSAGE_DEBUG=1 cargo run --bin probe claude

# 查看会话监工的实时检测结果
cargo run --bin probe watch
cargo run --bin probe watch devin claude codex

# 运行单元测试与静态检查
cargo test --lib && cargo clippy --all-targets
```

---

## 隐私与安全承诺

> *「我们只负责监视你的 AI 有没有摸鱼，绝不监视你本人。」*

- **100% 纯本地运行、零遥测：** 没有任何自建后端、埋点统计、云端同步或遥测上报，所有网络请求仅直连你启用的对应 AI 服务商接口。
- **对第三方应用严格只读：** 读取其他应用的 SQLite 数据库（`state.vscdb`、`Cookies`、`acp-messages/*.db`、`conversation-search.db`、`workbuddy.db`）全程采用只读模式（遇文件锁则复制临时快照读取），**绝不修改、绝不回写**其他软件的任何凭据或数据文件。
- **手动凭据仅存系统钥匙串：** 在设置里粘贴的 Token/Cookie 仅存入 macOS 登录钥匙串（service: `com.agentusage.app`），绝不明文落盘。
- **绝不泄露凭据日志：** 代码永不打印或记录 Token；开启 `AGENTUSAGE_DEBUG=1` 时自动对长字符串脱敏。
- **开箱支持系统代理：** 内置 `reqwest` 的 `macos-system-configuration` 特性，自动遵循 macOS 系统代理设置。

AgentUsage 在本机写入的文件仅包含：
- 应用配置：`~/Library/Application Support/com.agentusage.app/settings.json`
- 挨打记录：`~/Library/Application Support/com.agentusage.app/whips.jsonl`
- App 图标缓存：`~/Library/Caches/com.agentusage.app/icons/`

---

## 项目架构

<details>
<summary>点击展开目录结构</summary>

```text
agentusage/
├── build.sh                        # 一键环境配置 / 编译 / 开发运行 / 打包脚本
├── src/                            # React 19 + TypeScript + Three.js 前端
│   ├── App.tsx                     # 菜单栏主面板（额度 / 监工 / 排行榜 / 设置）
│   ├── components/
│   │   ├── Ball.tsx                # 桌面置顶 3D 悬浮小人条 + SVG 用量环
│   │   ├── Stage.tsx               # 全屏透明 3D 鞭策剧场
│   │   ├── WhipBoard.tsx           # 🏆 挨打排行榜与近期记录
│   │   ├── WatchdogPanel.tsx       # 会话监工开关、参数配置、会话列表与事件流
│   │   ├── ProviderCard.tsx        # 各家额度卡片与异常告警角标
│   │   ├── UsageBar.tsx            # 额度进度条与重置/到期倒计时
│   │   └── SettingsPanel.tsx       # 拖拽排序、手动钥匙串凭据、鞭策动作设置
│   └── three/
│       ├── character.ts            # 程序化 3D 卡通小人骨骼与动作曲线（待机/摸鱼/提问/挨打/狂笑）
│       └── props.ts                # 程序化 3D 皮鞭与巨型卡通巴掌道具
└── src-tauri/                      # Tauri 2 + Rust 后端
    └── src/
        ├── lib.rs                  # 托盘图标、多窗口调度、后台定时任务与 Tauri 命令
        ├── model.rs                # 统一的 ProviderUsage / UsageWindow 数据模型
        ├── settings.rs             # Settings 与 MonitorSettings 持久化
        ├── icons.rs                # macOS .app 图标提取与 PNG 缓存
        ├── whips.rs                # JSONL 挨打记录读写与排行榜聚合
        ├── providers/              # 9 家 Provider 适配器及纯函数 parse() 单元测试
        ├── secrets/                # macOS 钥匙串、只读 SQLite、Chromium/Electron safeStorage 解密
        ├── watchdog/               # WatchEngine + 各家会话扫描器 + CLI/ACP/AX 注入器
        └── bin/probe.rs            # CLI 真机探测与调试工具
```

</details>

---

## 免责声明

- 本项目所依赖的额度查询接口与本地会话检测均基于**非公开接口与本地存储结构**，若各服务商升级客户端或调整接口，可能需要相应适配（使用 `AGENTUSAGE_DEBUG=1 cargo run --bin probe` 可快速定位变化）。
- 文中提及的第三方产品名称与桌面端图标均归各自版权方所有。
- **在本项目的开发与使用过程中，没有任何真实 AI 受到物理伤害**（至于在「挨打排行榜」上颜面扫地的赛博自尊心，本店概不负责）。
