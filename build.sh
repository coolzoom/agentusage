#!/usr/bin/env bash
# AgentUsage 一键脚本：1 配置环境  2 编译  3 运行  4 打包 app
# 用法：./build.sh        交互选择
#       ./build.sh 1..4   直接执行
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$ROOT"
BUNDLE="$ROOT/src-tauri/target/release/bundle/macos/AgentUsage.app"

info() { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
ok()   { printf '\033[1;32m✔\033[0m %s\n' "$*"; }
die()  { printf '\033[1;31m✘ %s\033[0m\n' "$*" >&2; exit 1; }

confirm() {
  read -r -p "$1 [y/N] " a
  [[ "$a" =~ ^[Yy]$ ]]
}

load_toolchains() {
  [ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"
  export NVM_DIR="${NVM_DIR:-$HOME/.nvm}"
  if ! command -v node >/dev/null && [ -s "$NVM_DIR/nvm.sh" ]; then
    source "$NVM_DIR/nvm.sh"
  fi
}

require_env() {
  load_toolchains
  command -v cargo >/dev/null || die "缺少 Rust，先执行 ./build.sh 1"
  command -v npm >/dev/null || die "缺少 Node.js，先执行 ./build.sh 1"
  [ -d node_modules ] || die "缺少 node_modules，先执行 ./build.sh 1"
}

setup() {
  info "检查 macOS 环境"
  [ "$(uname)" = "Darwin" ] || die "仅支持 macOS"

  if ! xcode-select -p >/dev/null 2>&1; then
    info "安装 Xcode Command Line Tools（弹窗完成后重新运行本脚本）"
    xcode-select --install || true
    exit 1
  fi
  ok "Xcode CLT: $(xcode-select -p)"

  load_toolchains
  if ! command -v cargo >/dev/null; then
    confirm "未找到 Rust，是否通过 rustup 安装？" || die "需要 Rust"
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    source "$HOME/.cargo/env"
  fi
  ok "Rust: $(rustc --version)"

  if ! command -v node >/dev/null; then
    if command -v brew >/dev/null && confirm "未找到 Node.js，是否 brew install node？"; then
      brew install node
    else
      die "需要 Node.js >= 20（brew install node 或 nvm install --lts）"
    fi
  fi
  local major
  major="$(node -p 'process.versions.node.split(".")[0]')"
  [ "$major" -ge 20 ] || die "Node.js 版本过低：$(node -v)，需要 >= 20"
  ok "Node: $(node -v)  npm: $(npm -v)"

  info "安装前端依赖"
  if [ -f package-lock.json ]; then npm ci; else npm install; fi

  info "拉取 Rust 依赖"
  (cd src-tauri && cargo fetch)
  ok "环境配置完成"
}

compile() {
  require_env
  info "前端：类型检查 + 构建"
  npm run build
  info "Rust：编译 + 测试"
  (cd src-tauri && cargo build --bins && cargo test --lib)
  ok "编译完成"
}

run_dev() {
  require_env
  local pids
  pids="$(lsof -ti tcp:1420 -sTCP:LISTEN 2>/dev/null || true)"
  if [ -n "$pids" ]; then
    confirm "端口 1420 被占用（PID $pids，多半是上次未退出的 dev），结束它？" || die "端口 1420 被占用"
    kill $pids 2>/dev/null || true
    pkill -f 'target/debug/agentusage' 2>/dev/null || true
    sleep 1
  fi
  info "启动开发版（点击菜单栏图标查看，Ctrl+C 退出）"
  npm run tauri dev
}

package() {
  require_env
  info "打包 AgentUsage.app"
  npm run tauri build
  [ -d "$BUNDLE" ] || die "未找到产物：$BUNDLE"
  ok "产物：$BUNDLE ($(du -sh "$BUNDLE" | cut -f1))"
  if confirm "复制到 /Applications 并启动？"; then
    pkill -x agentusage 2>/dev/null || true
    rm -rf "/Applications/AgentUsage.app"
    cp -R "$BUNDLE" /Applications/
    xattr -dr com.apple.quarantine "/Applications/AgentUsage.app" 2>/dev/null || true
    open "/Applications/AgentUsage.app"
    ok "已安装并启动"
  else
    open -R "$BUNDLE"
  fi
}

choice="${1:-}"
if [ -z "$choice" ]; then
  cat <<'EOF'
AgentUsage
  1) 配置环境（Xcode CLT / Rust / Node / 依赖）
  2) 编译（前端 + Rust + 测试）
  3) 运行（开发模式）
  4) 打包 app
EOF
  read -r -p "选择 [1-4]: " choice
fi

case "$choice" in
  1) setup ;;
  2) compile ;;
  3) run_dev ;;
  4) package ;;
  *) die "无效选项：$choice" ;;
esac
