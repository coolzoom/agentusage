import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { ProviderUsage, SettingsView, WatchdogView } from "./types";
import { ProviderCard } from "./components/ProviderCard";
import { SettingsPanel } from "./components/SettingsPanel";
import { WatchdogPanel } from "./components/WatchdogPanel";
import { WhipBoard } from "./components/WhipBoard";

export default function App() {
  const [usage, setUsage] = useState<ProviderUsage[]>([]);
  const [loading, setLoading] = useState(false);
  const [settings, setSettings] = useState(false);
  const [watchdog, setWatchdog] = useState(false);
  const [board, setBoard] = useState(false);
  const [watchView, setWatchView] = useState<WatchdogView | null>(null);
  const [now, setNow] = useState(Date.now());
  const [pinned, setPinned] = useState(true);

  const togglePin = async () => {
    await invoke("set_pinned", { pinned: !pinned });
    setPinned(!pinned);
  };

  const refresh = async (force: boolean) => {
    setLoading(true);
    try {
      setUsage(await invoke<ProviderUsage[]>("refresh", { force }));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    invoke<ProviderUsage[]>("get_usage").then((u) => (u.length ? setUsage(u) : refresh(false)));
    invoke<SettingsView>("get_settings").then((v) => setPinned(v.settings.pin_panel));
    invoke<WatchdogView>("get_watchdog").then(setWatchView);
    const subs = [
      listen<ProviderUsage[]>("usage-updated", (e) => {
        setUsage(e.payload);
        setLoading(false);
      }),
      listen<WatchdogView>("watchdog-updated", (e) => setWatchView(e.payload)),
      listen("usage-refreshing", () => setLoading(true)),
      listen("popover-shown", () => {
        setNow(Date.now());
        refresh(false);
      }),
    ];
    const t = setInterval(() => setNow(Date.now()), 30000);
    return () => {
      clearInterval(t);
      subs.forEach((p) => p.then((f) => f()));
    };
  }, []);

  const suspicious = watchView?.sessions.filter((s) => s.state === "stalled" || s.state === "stopped").length ?? 0;
  const alertsByAgent = new Map<string, number>();
  watchView?.sessions.forEach((s) => {
    if (s.state === "stalled" || s.state === "stopped") alertsByAgent.set(s.agent, (alertsByAgent.get(s.agent) ?? 0) + 1);
  });

  return (
    <div className="panel">
      <div className="toolbar" data-tauri-drag-region>
        <span className="title" data-tauri-drag-region>
          AI 额度
        </span>
        <span className="spacer" data-tauri-drag-region />
        <button className={`icon pin ${pinned ? "active" : ""}`} title={pinned ? "已固定：失焦不隐藏" : "未固定：失焦自动隐藏"} onClick={togglePin}>
          📌
        </button>
        <button className="icon" title="刷新（重新读取凭据）" onClick={() => refresh(true)} disabled={loading}>
          <span className={loading ? "spin" : ""}>↻</span>
        </button>
        <button
          className={`icon watch ${suspicious > 0 ? "alert" : ""}`}
          title={suspicious > 0 ? `监工：${suspicious} 个会话疑似停止` : "监工"}
          onClick={() => {
            setWatchdog(!watchdog);
            setSettings(false);
            setBoard(false);
          }}
        >
          👁{suspicious > 0 && <span className="watch-badge">{suspicious}</span>}
        </button>
        <button className={`icon ${board ? "active" : ""}`} title="挨打排行榜" onClick={() => { setBoard(!board); setSettings(false); setWatchdog(false); }}>
          🏆
        </button>
        <button className="icon" title="设置" onClick={() => { setSettings(!settings); setWatchdog(false); setBoard(false); }}>
          ⚙
        </button>
        <button className="icon" title="退出" onClick={() => invoke("quit")}>
          ⏻
        </button>
      </div>
      <div className="scroll">
        {board ? (
          <WhipBoard onClose={() => setBoard(false)} />
        ) : watchdog ? (
          <WatchdogPanel onClose={() => setWatchdog(false)} />
        ) : settings ? (
          <SettingsPanel onClose={() => setSettings(false)} />
        ) : usage.length === 0 ? (
          <div className="empty muted">{loading ? "正在读取…" : "未启用任何 Agent"}</div>
        ) : (
          usage.map((u) => <ProviderCard key={u.id} u={u} now={now} alerts={alertsByAgent.get(u.id) ?? 0} />)
        )}
      </div>
      <div className="edge edge-l" title="拖动调整宽度" onMouseDown={(e) => { e.preventDefault(); getCurrentWindow().startResizeDragging("West"); }} />
      <div className="edge edge-r" title="拖动调整宽度" onMouseDown={(e) => { e.preventDefault(); getCurrentWindow().startResizeDragging("East"); }} />
      <div className="grip" title="拖动调整大小" onMouseDown={(e) => { e.preventDefault(); getCurrentWindow().startResizeDragging(e.clientX < window.innerWidth / 2 ? "SouthWest" : "SouthEast"); }} />
    </div>
  );
}
