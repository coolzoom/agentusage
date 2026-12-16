<div align="center">

# AgentUsage

### The Quota Accountant, 24/7 Watchdog, and 3D Disciplinary Committee for Your AI Coding Agents

**English** · [简体中文](./README.zh-CN.md)

[![macOS](https://img.shields.io/badge/macOS-11.0%2B-000000?logo=apple&logoColor=white)](#quick-start)
[![Tauri 2](https://img.shields.io/badge/Tauri-2.x-24C8DB?logo=tauri&logoColor=white)](#architecture)
[![Rust](https://img.shields.io/badge/Rust-2021-DEA584?logo=rust&logoColor=black)](#architecture)
[![React 19](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)](#architecture)
[![Three.js](https://img.shields.io/badge/Three.js-3D%20Squad-000000?logo=threedotjs&logoColor=white)](#3-3d-whip-stage--constructive-performance-reviews)
[![Supported Agents](https://img.shields.io/badge/AI%20Agents-9%20Supported-10A37F)](#supported-ai-agents)

<br/>

<img src="./docs/images/hero-banner.jpg" alt="AgentUsage 3D Agent Squad with usage halo rings — one agent caught yawning under the spotlight" width="90%" />

*Five agents hard at work. One agent stretching and yawning on company time. Now you'll know within 30 seconds.*

</div>

---

## Why Does This Exist?

If you're a modern developer, you're probably bankrolling an entire Avengers roster of AI coding assistants: **ChatGPT Codex, Claude, Cursor, Devin, Trae, CodeBuddy, WorkBuddy, Qoder, Antigravity**... and living with two chronic headaches:

1. **Quota Roulette:** Every tool resets on a completely different cosmic calendar — 5-hour rolling windows, daily limits, weekly caps, Stripe billing cycles, one-shot bonus packs, mysterious credit pools. You only discover you're out of juice right in the middle of a refactor.
2. **Quiet Quitting Mid-Turn:** You hand an agent a big task, go brew a pour-over coffee, come back 25 minutes later, and discover it froze mid-`tool_use` 24 minutes ago — staring blankly at the void while billing you nothing in tokens and everything in emotional damage.

**AgentUsage** is a lightweight native macOS menu bar app (Tauri 2 + Rust + React + Three.js) that puts all 9 agents' quotas in one place, monitors their sessions in the background, automatically nudges stalled agents back to work — and when you want to intervene personally, summons a **full-screen 3D disciplinary theater** while all your other AI agents point and laugh from the sidelines.

---

## Key Features

### 1. Menu Bar Quota Dashboard & 3D Floating Agent Squad

<div align="center">
  <img src="./docs/images/usage-monitor.png" alt="AgentUsage real macOS menu bar quota monitor showing 8 AI agents with reset countdowns and masked accounts" width="76%" />
  <br/>
  <sub><em>Actual macOS menu bar popover (resized to 2 columns; accounts masked). Every provider's real reset cadence, progress bar, and countdown in one glance.</em></sub>
</div>

- **9 AI Agents, One Unified View:** Automatically reads local app state, official `agy` CLI quotas, macOS Keychain, VS Code `state.vscdb`, and Chromium/Electron `safeStorage` cookies (strictly read-only — never modifies other apps' files).
- **Native Reset Cadences:** Displays each provider's *actual* billing model — 5-hour session windows, daily/weekly/monthly limits, billing cycles, one-shot resource packs, USD overage, and credit balances — complete with live countdowns and color-coded urgency (`green` → `amber ≥ 80%` → `red ≥ 95%`).
- **Always-on-Top 3D Desktop Squad:** A single low-overhead Three.js WebGL strip (capped at 24 FPS, auto-paused when collapsed/hidden) puts your enabled agents right on your desktop as toon-shaded 3D mini-characters:
  - Their heads wear the **real `.app` icons** extracted from `/Applications/*.app`.
  - Concentric **SVG neon rings** around each head visualize every active usage window (hover any ring for exact % and reset countdown).
  - Working normally? They gently breathe and sway.
  - Caught stalling? They visibly **slouch, droop their heads, stretch both arms up in a lazy yawn every 5 seconds**, and get slapped with a red alert badge.
- **Zero-Friction Desktop Controls:**

| Action on the Floating Bar | Result |
| :--- | :--- |
| **Left-click an agent** | Summon the full-screen 3D Whip Stage (interrogate → discipline → nudge!) |
| **Drag anywhere** | Move the floating squad across monitors (position is remembered) |
| **Right-click** | Pop open / hide the detailed quota, watchdog & leaderboard panel |
| **Click `‹` / `›` pill** | Collapse the entire squad into a tiny traffic-light status dot |

---

### 2. 24/7 Session Watchdog — "No Quiet Quitting Allowed"

<div align="center">
  <img src="./docs/images/watchdog-dashboard.jpg" alt="Watchdog radar scanning code windows and spotting a sleeping agent on the floating bar" width="88%" />
</div>

Instead of dumb "CPU = 0%" guessing, AgentUsage reads each agent's real local session artifacts to distinguish **"legitimately finished its turn"** from **"died or froze mid-task"**:

| Agent | How Slacking Is Detected | How It Gets Nudged Back to Work | Mode |
| :--- | :--- | :--- | :---: |
| **Devin** | `~/Library/Application Support/Devin/User/acp-messages/*.db` + WAL mtime; last message kind in `tool_call` / `agent_thought` / `plan` / `user_message` | Headless `devin acp` JSON-RPC (`initialize` → `authenticate` → `session/list` → `session/load` with force-close takeover if locked → `session/prompt`) | Auto-nudge ready |
| **Claude Code** | `~/.claude/projects/**/*.jsonl` (excluding `subagents/`) ends mid-turn + `claude` process check | Headless `claude -r <id> -p "<text>"` | Auto-nudge ready |
| **Codex** | `~/.codex/sessions/**/rollout-*.jsonl` has `task_started` without matching `task_complete` / `turn_aborted` + process check | Headless `codex exec resume <id> "<text>" --json` | Auto-nudge ready |
| **Cursor** | `conversation-search.db` `updated_at` + `cursor-agent-worker` PID liveness | macOS Accessibility keystroke (`osascript`) | Experimental (notify-only by default) |
| **WorkBuddy** | App process liveness + App Support activity | macOS Accessibility keystroke (`osascript`) | Experimental (notify-only by default) |

**Anti-Runaway Guardrails:**
- Configurable scan interval (`30s`), stall threshold (`3 min`), and grace period (`60s`) with native macOS notifications — click **Cancel** if you actually *wanted* it to pause.
- Customizable nudge prompt (defaults to `"continue"`).
- Per-session `max_nudges` (default `3`) and `cooldown_minutes` (default `10 min`) so a truly broken session won't burn your wallet in an infinite loop.

---

### 3. 3D Whip Stage — "Constructive Performance Reviews"

<div align="center">
  <img src="./docs/images/whip-stage.jpg" alt="Full-screen 3D Whip Stage with spotlight, bullwhip, cartoon glove, and laughing bystander agents" width="88%" />
</div>

Left-click any agent on the floating bar and a **transparent full-screen Three.js theater** drops right over your current monitor:

1. **The Spotlight:** The accused agent gets dragged center stage, scaled up **1.7×** under a dramatic spotlight, shrugging innocently with a speech bubble:
   > ***"为什么打我？" ("Why are you hitting me?")***
2. **File the Charges** (click or press keys `1`–`4`, or hit `Esc` to forgive and walk away):
   - `1` **Slacking (`偷懒`)** — Caught yawning instead of shipping
   - `2` **Interrupted (`中断`)** — Ghosted you halfway through a tool call
   - `3` **Too Dumb (`太傻`)** — Hallucinated an API from an alternate universe
   - `4` **Mistake (`犯错`)** — Broke the build and said *"Everything looks great!"*
3. **Deliver the Feedback** (pick your weapon in Settings → `whip_action`):
   - **Bullwhip (`whip`)**: Procedural 3D `CatmullRomCurve3` leather whip cracks twice; victim hops in the air and flashes red.
   - **Face Slap (`slap`)**: Giant 3D cartoon palm swoops across the screen, leaving a rosy slap mark on the cheek.
   - **Spank (`spank`)**: Victim turns 180°, bends over, takes two smacks, and hops around holding a reddened rear.
   - **Random (`random`)**: Surprise HR roulette!
4. **Peak Peer Pressure:** Complete with **screen shake**, **white impact flashes**, giant comic **`啪！`** text, a tearful **`呜呜…`** bubble — while **every other AI agent on the sidelines erupts into synchronized belly-laughing animations** with bouncing *`哈哈哈` / `噗哈哈` / `笑死` / `hhh`* captions!
5. **Actual Productivity:** While the show plays, Rust asynchronously nudges all stalled sessions of that agent in parallel and flashes the real verdict (`Nudged N` / `Working` / `Not Watched` / `Failed N`).

```mermaid
flowchart LR
    A["😴 Agent stalls mid-turn"] --> B["👁️ Watchdog spots slacker<br/>(3D character yawns + red badge)"]
    B -->|Auto mode| C["⏱️ Grace countdown<br/>(macOS notification + Cancel)"]
    B -->|Manual left-click| D["🔦 Full-screen 3D Whip Stage<br/>'Why are you hitting me?'"]
    D -->|"Pick felony 1-4<br/>(or Esc to spare)"| E["💥 Bullwhip / Slap / Spank<br/>+ Sideline agents laughing"]
    C --> F["⚡ Headless CLI / ACP / AX<br/>injects 'continue'"]
    E --> F
    F -->|"At least 1 stalled session nudged"| G["🏆 Logged to Hall of Shame<br/>(whips.jsonl)"]
    F -->|"Was actually working!"| H["😌 Stress relieved<br/>(Record stays spotless)"]
```

---

### 4. Hall of Shame — The Whip Leaderboard 🏆

<div align="center">
  <img src="./docs/images/hall-of-shame.jpg" alt="Hall of Shame 3D podium with blushing #1 champion holding golden trophy and ice pack" width="88%" />
</div>

Click the **🏆** trophy icon in the menu bar panel to audit which AI employee needs the most "mentorship":

- **Time Filters:** Switch seamlessly between **Today**, **7 Days**, and **All Time**.
- **Podium & Breakdown:** 🥇🥈🥉 rankings, visual bar meters, and per-agent breakdown chips by **offense** (`Slacking`, `Interrupted`, `Too Dumb`, `Mistake`) and **disciplinary method** (`Whip`, `Slap`, `Spank`).
- **Recent Rap Sheet:** Scrollable timeline of the last 50 disciplinary actions (`whips.jsonl`), with a one-click Clear button.
- **Fair-Play Union Clause:** Only manual whippings that *actually nudged a stalled session* are written to the leaderboard. Clicking an innocent, hard-working agent still plays the animation to let you blow off steam — without framing an honest worker!

---

## Supported AI Agents

| Agent | Automatic Credential Chain (Read-Only) | Quota & Reset Windows Shown | Watchdog |
| :--- | :--- | :--- | :---: |
| **ChatGPT Codex** | `~/.codex/auth.json` (respects `CODEX_HOME`) | 5h / Daily / Weekly / Monthly rate limits, extra feature limits, Credits balance | ✅ CLI resume |
| **Claude** | Claude Code OAuth (Keychain / `~/.claude/.credentials.json`) → Browser cookies (`claude.ai`) → `Claude.app` cookies → Manual Cookie / `sessionKey` | 5h session, Weekly (All / Opus / Sonnet / OAuth), Monthly extra USD | ✅ CLI resume |
| **Cursor** | `Cursor.app` `state.vscdb` (Electron `safeStorage`) → Browser cookies (`cursor.com`) → Manual Cookie | Plan total %, API model USD (+ bonus), Auto/Composer %, On-Demand & Team USD, legacy requests | 🧪 AX keystroke |
| **Devin** | `Devin.app` / `Windsurf.app` `state.vscdb` (+ offline cached protobuf fallback!) | Daily %, Weekly %, Prompt Credits, Overage USD | ✅ ACP JSON-RPC |
| **Trae** | Browser cookies (`trae.cn` / `trae.ai`, Auto/CN/Global) → Manual `Cloud-IDE-JWT` → Local cache plan | Monthly subscription, one-shot packs, total Credits | — |
| **CodeBuddy** | IDE `SecretStorage` (CodeBuddy / VS Code / Cursor / Trae / etc.) → Browser cookies (`workbuddy.cn` / `codebuddy.cn`) → Manual Bearer Token | Recurring daily/weekly/monthly cycles + merged bonus packs | — |
| **WorkBuddy** | Shared Tencent Bearer Token (with CodeBuddy) + local `~/.workbuddy/workbuddy.db` | Account packages + local today / this-month credit spend | 🧪 AX keystroke |
| **Qoder** | Auto-detects CN/Global (`~/.qoder-cn` / `~/.qoder`) + Browser cookies (`qoder.com` / `qoder.com.cn`) → Manual Cookie | Monthly plan credits + resource packs (earliest expiry) | — |
| **Antigravity** | Official `agy usage --json` CLI (`~/.gemini/bin/agy`, `$PATH`, etc., requires `>= 1.5.22`) | Per-model-group (Gemini / Claude & GPT) 5h & Weekly quotas with reset countdowns | — |

> **Supported browsers for automatic cookie lookup:** Google Chrome, Microsoft Edge, Brave, and Arc (across `Default` and `Profile *`).

---

## Quick Start

### Prerequisites

- **macOS 11.0+** (Apple Silicon or Intel)
- **Xcode Command Line Tools**, **Rust** (stable), and **Node.js ≥ 20** (the bundled `./build.sh 1` can install/verify these for you!)

### One-Command Script (Recommended)

```bash
git clone https://github.com/coolzoom/agentusage.git
cd agentusage

# Interactive menu (1: setup env, 2: build & test, 3: run dev, 4: package .app)
./build.sh

# Or run a step directly:
./build.sh 1   # Check/install Xcode CLT, Rust, Node, npm & Cargo deps
./build.sh 2   # Type-check, build frontend + Rust, run unit tests
./build.sh 3   # Launch in dev mode (menu bar icon + floating 3D squad)
./build.sh 4   # Build release AgentUsage.app (with prompt to copy to /Applications)
```

### Manual Commands

```bash
npm install
npm run tauri dev      # Development mode (tray icon + floating 3D bar, no Dock icon)
npm run tauri build    # Release bundle → src-tauri/target/release/bundle/macos/AgentUsage.app
```

### macOS Permissions Notes

- **Keychain Prompt (first run):** When auto-reading browser cookies or IDE `SecretStorage` (`Chrome Safe Storage`, `Cursor Safe Storage`, `Claude Code-credentials`, etc.), macOS will ask for Keychain access. Click **"Always Allow"** so background refreshes never bother you again.
- **Accessibility Permission (optional):** Only required if you enable keystroke nudging for **Cursor** or **WorkBuddy** (*System Settings → Privacy & Security → Accessibility*). **Devin, Claude Code, and Codex** work headlessly via CLI/ACP and don't need Accessibility permissions at all.

---

## CLI Probe & Debugging

Built-in diagnostic binary for inspecting normalized usage, raw API shapes (redacted), and watchdog signals without opening the UI:

```bash
cd src-tauri

# Query all enabled providers (or specify one/more)
cargo run --bin probe
cargo run --bin probe claude codex cursor

# Print redacted raw JSON shapes (strings > 48 chars automatically masked)
AGENTUSAGE_DEBUG=1 cargo run --bin probe claude

# Inspect watchdog session detection
cargo run --bin probe watch
cargo run --bin probe watch devin claude codex

# Run unit tests & lints
cargo test --lib && cargo clippy --all-targets
```

---

## Privacy & Security

> *"We spy on your AI agents so they don't slack off. We never spy on you."*

- **100% Local, Zero Telemetry:** AgentUsage talks *only* directly to the respective AI providers' usage endpoints you've enabled. There is no backend server, no analytics, no crash reporter, and no cloud sync.
- **Strictly Read-Only on Third-Party Data:** Other apps' SQLite databases (`state.vscdb`, `Cookies`, `acp-messages/*.db`, `conversation-search.db`, `workbuddy.db`) are opened read-only (falling back to a temporary snapshot copy if locked). AgentUsage **never** modifies or writes back to any other app's files.
- **Keychain Storage for Manual Credentials:** Any manually pasted tokens or cookies are stored exclusively in your macOS login Keychain (service `com.agentusage.app`), never written to disk in plaintext.
- **Zero Secret Logging:** Tokens and cookies are never logged or printed; `AGENTUSAGE_DEBUG=1` automatically redacts long strings.
- **System Proxy Ready:** Built with `reqwest`'s `macos-system-configuration` feature, so your macOS system proxy works out of the box.

Local files created by AgentUsage:
- Settings: `~/Library/Application Support/com.agentusage.app/settings.json`
- Whip history: `~/Library/Application Support/com.agentusage.app/whips.jsonl`
- Cached `.app` icons: `~/Library/Caches/com.agentusage.app/icons/`

---

## Architecture

<details>
<summary>Click to view project layout</summary>

```text
agentusage/
├── build.sh                        # One-stop setup / build / dev / package script
├── src/                            # React 19 + TypeScript + Three.js frontend
│   ├── App.tsx                     # Menu bar popover panel (usage / watchdog / leaderboard / settings)
│   ├── components/
│   │   ├── Ball.tsx                # Always-on-top 3D floating agent bar + SVG usage rings
│   │   ├── Stage.tsx               # Full-screen transparent 3D Whip Stage theater
│   │   ├── WhipBoard.tsx           # 🏆 Hall of Shame leaderboard & recent log
│   │   ├── WatchdogPanel.tsx       # Session monitor, toggles, countdowns & event feed
│   │   ├── ProviderCard.tsx        # Per-agent quota card & alert badges
│   │   ├── UsageBar.tsx            # Window progress bar & reset countdown
│   │   └── SettingsPanel.tsx       # Drag-to-sort agents, manual Keychain tokens, whip weapon picker
│   └── three/
│       ├── character.ts            # Procedural toon 3D agent rig & pose animations (idle/stalled/ask/hit/laugh)
│       └── props.ts                # Procedural 3D Bullwhip & Giant Cartoon Palm
└── src-tauri/                      # Tauri 2 + Rust backend
    └── src/
        ├── lib.rs                  # Tray icon, window layout, background loops & Tauri commands
        ├── model.rs                # Unified ProviderUsage & UsageWindow schema
        ├── settings.rs             # Settings & MonitorSettings persistence
        ├── icons.rs                # macOS .app icon extractor (.icns → cached PNG)
        ├── whips.rs                # JSONL whip recorder & leaderboard aggregation
        ├── providers/              # 9 provider adapters + pure parse() functions with unit tests
        ├── secrets/                # macOS Keychain, read-only SQLite, Chromium/Electron safeStorage decryptor
        ├── watchdog/               # WatchEngine + per-agent scanners + CLI/ACP/AX nudge injectors
        └── bin/probe.rs            # CLI diagnostic tool
```

</details>

---

## Disclaimer

- Provider quota lookups and session detectors rely on **unofficial / undocumented** local storage schemas and web endpoints. When providers update their apps or APIs, adapters may need adjustments (`AGENTUSAGE_DEBUG=1 cargo run --bin probe` makes fixing them quick!).
- All third-party product names and app icons belong to their respective owners.
- **No actual AI agents were harmed in the making of this app.** (Their egos on the Hall of Shame, however, are another story.)
