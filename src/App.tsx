import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { ProviderUsage } from "./types";
import { ProviderCard } from "./components/ProviderCard";
import { SettingsPanel } from "./components/SettingsPanel";

export default function App() {
  const [usage, setUsage] = useState<ProviderUsage[]>([]);
  const [loading, setLoading] = useState(false);
  const [settings, setSettings] = useState(false);
  const [now, setNow] = useState(Date.now());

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
      <div className="toolbar">
        <span className="title">AI 额度</span>
        <span className="spacer" />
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
    </div>
  );
}
