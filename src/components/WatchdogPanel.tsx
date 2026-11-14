import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { SettingsView, WatchedSession, WatchdogView } from "../types";

const STATE_ICON: Record<string, string> = { running: "▶", idle: "—", stalled: "⚠", stopped: "✕" };
const STATE_LABEL: Record<string, string> = { running: "运行中", idle: "空闲", stalled: "疑似卡住", stopped: "已停止" };
const KIND_LABEL: Record<string, string> = { suspicious: "检出", recovered: "恢复", nudge: "催促", nudge_failed: "催促失败", gave_up: "放弃" };

function fmtAgo(secs: number, now: number) {
  const d = Math.max(0, Math.floor(now / 1000) - secs);
  if (d < 60) return `${d}s 前`;
  if (d < 3600) return `${Math.floor(d / 60)}m 前`;
  if (d < 86400) return `${Math.floor(d / 3600)}h 前`;
  return `${Math.floor(d / 86400)}d 前`;
}

function SessionRow({ s, now, onChanged }: { s: WatchedSession; now: number; onChanged: () => void }) {
  const suspicious = s.state === "stalled" || s.state === "stopped";
  const pendingIn = s.pending_nudge_at ? Math.max(0, s.pending_nudge_at - Math.floor(now / 1000)) : null;
  return (
    <div className={`watch-session ${suspicious ? "warn" : ""}`}>
      <span className="watch-state" title={STATE_LABEL[s.state]}>
        {STATE_ICON[s.state]}
      </span>
      <div className="watch-main">
        <div className="watch-title">
          <b>{s.agent}</b> {s.title ?? s.id}
        </div>
        <div className="muted small">
          {s.reason} · {fmtAgo(s.last_activity, now)}
          {s.nudges > 0 && ` · 已催 ${s.nudges} 次`}
          {pendingIn !== null && ` · ${pendingIn}s 后自动催促`}
        </div>
      </div>
      {suspicious && (
        <div className="watch-actions">
          {pendingIn !== null && <button onClick={() => invoke("dismiss_nudge", { agent: s.agent, session: s.id }).then(onChanged)}>取消</button>}
          <button
            className="primary"
            onClick={() =>
              invoke("nudge_now", { agent: s.agent, session: s.id })
                .then((m) => alert(m))
                .catch((e) => alert(`催促失败：${e}`))
                .finally(onChanged)
            }
          >
            立即催促
          </button>
        </div>
      )}
    </div>
  );
}

export function WatchdogPanel({ onClose }: { onClose: () => void }) {
  const [view, setView] = useState<WatchdogView | null>(null);
  const [sv, setSv] = useState<SettingsView | null>(null);
  const [now, setNow] = useState(Date.now());
  const [msg, setMsg] = useState("");

  const load = () => {
    invoke<WatchdogView>("get_watchdog").then(setView);
    invoke<SettingsView>("get_settings").then(setSv);
  };
  useEffect(() => {
    load();
    const un = listen<WatchdogView>("watchdog-updated", (e) => setView(e.payload));
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => {
      clearInterval(t);
      un.then((f) => f());
    };
  }, []);
  if (!view || !sv) return null;

  const m = sv.settings.monitor;
  const names = Object.fromEntries(view.watchable);
  const update = (patch: Partial<typeof m>) => setSv({ ...sv, settings: { ...sv.settings, monitor: { ...m, ...patch } } });

  const toggleWatch = async (id: string, on: boolean) => {
    await invoke("set_watching", { id, enabled: on });
    update({ watched: on ? [...m.watched, id] : m.watched.filter((w) => w !== id), auto_nudge: on ? m.auto_nudge : m.auto_nudge.filter((w) => w !== id) });
  };
  const toggleAuto = async (id: string, on: boolean) => {
    await invoke("set_auto_nudge", { id, enabled: on });
    update({ auto_nudge: on ? [...m.auto_nudge, id] : m.auto_nudge.filter((w) => w !== id) });
  };

  const save = async () => {
    await invoke("save_settings", { settings: sv.settings });
    setMsg("已保存");
    load();
  };

  return (
    <div className="settings watchdog">
      <h3>会话监工</h3>
      <div className="row">
        <label>
          <input type="checkbox" checked={m.enabled} onChange={(e) => update({ enabled: e.target.checked })} /> 启用监工
        </label>
      </div>
      {!view.ax_trusted && <p className="muted small">⚠ 未授予「辅助功能」权限：Cursor/WorkBuddy 无法模拟按键催促（系统设置 → 隐私与安全性 → 辅助功能）。Devin/Claude/Codex 走 CLI，不受影响。</p>}
      <div className="row watch-agent-grid">
        {view.watchable.map(([id]) => (
          <div key={id} className="watch-agent">
            <label>
              <input type="checkbox" checked={m.watched.includes(id)} onChange={(e) => toggleWatch(id, e.target.checked)} /> {names[id]}
            </label>
            <label className="muted small" title="检出停止后自动发送催促文本；关闭则仅通知">
              <input type="checkbox" disabled={!m.watched.includes(id)} checked={m.auto_nudge.includes(id)} onChange={(e) => toggleAuto(id, e.target.checked)} /> 自动催促
            </label>
          </div>
        ))}
      </div>
      <div className="row">
        <label>停更判定（分钟）</label>
        <input type="number" min={1} max={60} value={m.stall_minutes} onChange={(e) => update({ stall_minutes: Number(e.target.value) || 3 })} />
      </div>
      <div className="row">
        <label>催促宽限（秒）</label>
        <input type="number" min={10} max={600} value={m.nudge_delay_secs} onChange={(e) => update({ nudge_delay_secs: Number(e.target.value) || 60 })} />
      </div>
      <div className="row">
        <label>催促文本</label>
        <input value={m.nudge_text} onChange={(e) => update({ nudge_text: e.target.value })} />
      </div>
      <div className="row">
        <label>单会话最多催促</label>
        <input type="number" min={1} max={10} value={m.max_nudges} onChange={(e) => update({ max_nudges: Number(e.target.value) || 3 })} />
      </div>
      <h3>受监控会话</h3>
      {view.sessions.length === 0 && <p className="muted small">近 24h 无活跃会话</p>}
      {view.sessions.map((s) => (
        <SessionRow key={`${s.agent}:${s.id}`} s={s} now={now} onChanged={load} />
      ))}
      <h3>事件</h3>
      {view.events.slice(0, 20).map((e, i) => (
        <div key={i} className="muted small watch-event">
          {fmtAgo(e.at, now)} [{e.agent}] {KIND_LABEL[e.kind] ?? e.kind} {e.session}：{e.detail}
        </div>
      ))}
      <div className="actions">
        <span className="muted small">{msg}</span>
        <button onClick={onClose}>返回</button>
        <button className="primary" onClick={save}>
          保存参数
        </button>
      </div>
    </div>
  );
}
