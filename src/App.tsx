import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { ProviderUsage, SettingsView } from "./types";
import { ProviderCard } from "./components/ProviderCard";
import { SettingsPanel } from "./components/SettingsPanel";

export default function App() {
  const [usage, setUsage] = useState<ProviderUsage[]>([]);
  const [loading, setLoading] = useState(false);
  const [settings, setSettings] = useState(false);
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
    const subs = [
      listen<ProviderUsage[]>("usage-updated", (e) => {
        setUsage(e.payload);
        setLoading(false);
      }),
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
        <button className="icon" title="设置" onClick={() => setSettings(!settings)}>
          ⚙
        </button>
        <button className="icon" title="退出" onClick={() => invoke("quit")}>
          ⏻
        </button>
      </div>
      <div className="scroll">
        {settings ? (
          <SettingsPanel onClose={() => setSettings(false)} />
        ) : usage.length === 0 ? (
          <div className="empty muted">{loading ? "正在读取…" : "未启用任何 Agent"}</div>
        ) : (
          usage.map((u) => <ProviderCard key={u.id} u={u} now={now} />)
        )}
      </div>
      <div className="edge edge-l" title="拖动调整宽度" onMouseDown={(e) => { e.preventDefault(); getCurrentWindow().startResizeDragging("West"); }} />
      <div className="edge edge-r" title="拖动调整宽度" onMouseDown={(e) => { e.preventDefault(); getCurrentWindow().startResizeDragging("East"); }} />
      <div className="grip" title="拖动调整大小" onMouseDown={(e) => { e.preventDefault(); getCurrentWindow().startResizeDragging(e.clientX < window.innerWidth / 2 ? "SouthWest" : "SouthEast"); }} />
    </div>
  );
}
