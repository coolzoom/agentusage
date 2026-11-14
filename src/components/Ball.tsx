import { useEffect, useRef, useState, type MouseEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { ProviderUsage, WatchdogView, WatchedSession } from "../types";
import { countdown, kindLabel, level } from "../format";

const CORE_R = 22;
const RING_W = 4;
const GAP = 2;
const PAD = 3;
const ROW_GAP = 4;
const ROW_PAD = 2;
const DRAG_THRESHOLD = 3;
const HANDLE = 18;
const COLLAPSED_KEY = "ball-collapsed";

interface Ring {
  key: string;
  label: string;
  pct: number;
  resetsAt: string | null;
}

interface BallNudge {
  supported: boolean;
  monitoring: boolean;
  nudged: string[];
  failed: string[];
}

type Tone = "ok" | "warn" | "crit";

function ringsOf(u: ProviderUsage): Ring[] {
  return u.windows
    .filter((w) => w.used_percent != null)
    .map((w, i) => ({ key: `${u.id}:${i}`, label: w.label || kindLabel[w.kind], pct: Math.min(100, Math.max(0, w.used_percent!)), resetsAt: w.resets_at }));
}

const ballSize = (rings: number) => 2 * (CORE_R + GAP + rings * (RING_W + GAP) + PAD);

function AgentBall({ u, icon, stalled, onPress }: { u: ProviderUsage; icon?: string; stalled: WatchedSession[]; onPress: (e: MouseEvent, click: () => void) => void }) {
  const [hover, setHover] = useState<Ring | null>(null);
  const [busy, setBusy] = useState(false);
  const [whipping, setWhipping] = useState(false);
  const [flash, setFlash] = useState<{ text: string; tone: Tone } | null>(null);

  useEffect(() => {
    if (!flash) return;
    const t = setTimeout(() => setFlash(null), 2500);
    return () => clearTimeout(t);
  }, [flash]);

  const rings = ringsOf(u);
  const size = ballSize(rings.length);
  const c = size / 2;
  const healthy = u.status.type === "ok" || u.status.type === "stale";

  const nudge = async () => {
    if (busy) return;
    setWhipping(true);
    setBusy(true);
    try {
      const r = await invoke<BallNudge>("ball_nudge", { agent: u.id });
      if (!r.supported) setFlash({ text: "不支持", tone: "warn" });
      else if (!r.monitoring) setFlash({ text: "未监工", tone: "warn" });
      else if (r.failed.length) setFlash({ text: `失败${r.failed.length}`, tone: "crit" });
      else if (r.nudged.length) setFlash({ text: `鞭策${r.nudged.length}`, tone: "ok" });
      else setFlash({ text: "在干活", tone: "ok" });
    } catch {
      setFlash({ text: "失败", tone: "crit" });
    } finally {
      setBusy(false);
    }
  };

  const lines = rings.map((r) => `${r.label} ${r.pct.toFixed(0)}%${r.resetsAt ? `（${countdown(r.resetsAt, Date.now())}后重置）` : ""}`);
  const statusMsg = u.status.type === "ok" ? null : u.status.message;
  const tip = [u.name, ...lines, statusMsg, stalled.length ? `${stalled.length} 个会话停下了` : null, "左键鞭策 · 拖动移动 · 右键面板"].filter(Boolean).join("\n");

  let overlay: string | null = null;
  if (busy) overlay = "…";
  else if (flash) overlay = flash.text;
  else if (hover) overlay = `${hover.pct.toFixed(0)}%`;

  return (
    <div className={`agent-ball ${healthy ? "" : "dim"}`} style={{ width: size, height: size }} title={tip} data-agent={u.id}>
      <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`}>
        {rings.map((r, i) => {
          const rad = CORE_R + GAP + RING_W / 2 + i * (RING_W + GAP);
          const circ = 2 * Math.PI * rad;
          return (
            <g key={r.key} onMouseEnter={() => setHover(r)} onMouseLeave={() => setHover((h) => (h?.key === r.key ? null : h))}>
              <circle className="ring-track" cx={c} cy={c} r={rad} strokeWidth={RING_W} />
              <circle
                className={`ring-fill ${level(r.pct)} ${hover?.key === r.key ? "hot" : ""}`}
                cx={c}
                cy={c}
                r={rad}
                strokeWidth={RING_W}
                strokeDasharray={`${(circ * Math.max(r.pct, 0.5)) / 100} ${circ}`}
                transform={`rotate(-90 ${c} ${c})`}
              />
              <circle className="ring-hit" cx={c} cy={c} r={rad} strokeWidth={RING_W + GAP} />
            </g>
          );
        })}
      </svg>
      <div
        className={`ball-core ${stalled.length ? "alert" : ""} ${whipping ? "whipped" : ""} ${flash ? `flash-${flash.tone}` : ""}`}
        style={{ width: CORE_R * 2, height: CORE_R * 2 }}
        onMouseDown={(e) => onPress(e, nudge)}
        onAnimationEnd={(e) => e.animationName === "ball-whip" && setWhipping(false)}
      >
        {icon ? <img className="ball-icon" src={icon} alt="" draggable={false} /> : <span className="ball-letter">{u.name.slice(0, 1)}</span>}
        {overlay && <span className="ball-overlay">{overlay}</span>}
        {stalled.length > 0 && !overlay && <span className="ball-badge">{stalled.length}</span>}
      </div>
    </div>
  );
}

export function Ball() {
  const [usage, setUsage] = useState<ProviderUsage[]>([]);
  const [watch, setWatch] = useState<WatchdogView | null>(null);
  const [icons, setIcons] = useState<Record<string, string>>({});
  const [collapsed, setCollapsed] = useState(() => localStorage.getItem(COLLAPSED_KEY) === "1");
  const press = useRef<{ x: number; y: number; dragging: boolean; click: () => void } | null>(null);

  useEffect(() => {
    invoke<ProviderUsage[]>("get_usage").then(setUsage);
    invoke<WatchdogView>("get_watchdog").then(setWatch);
    const subs = [listen<ProviderUsage[]>("usage-updated", (e) => setUsage(e.payload)), listen<WatchdogView>("watchdog-updated", (e) => setWatch(e.payload))];
    return () => subs.forEach((p) => p.then((f) => f()));
  }, []);

  const idsKey = usage.map((u) => u.id).join(",");
  useEffect(() => {
    if (!idsKey) return;
    invoke<Record<string, string>>("agent_icons", { ids: idsKey.split(",") }).then(setIcons);
  }, [idsKey]);

  const sizes = usage.map((u) => ballSize(ringsOf(u).length));
  const ballsWidth = sizes.length ? sizes.reduce((a, b) => a + b, 0) + ROW_GAP * (sizes.length - 1) : ballSize(0);
  const width = collapsed ? HANDLE + ROW_PAD * 2 : HANDLE + ROW_GAP + ballsWidth + ROW_PAD * 2;
  const height = collapsed ? HANDLE + ROW_PAD * 2 : (sizes.length ? Math.max(...sizes) : ballSize(0)) + ROW_PAD * 2;

  const toggleCollapsed = () => {
    setCollapsed((v) => {
      localStorage.setItem(COLLAPSED_KEY, v ? "0" : "1");
      return !v;
    });
  };
  const anyStalled = watch?.sessions.some((s) => usage.some((u) => u.id === s.agent) && (s.state === "stalled" || s.state === "stopped")) ?? false;
  const maxPct = usage.flatMap(ringsOf).reduce<number | null>((m, r) => (m == null ? r.pct : Math.max(m, r.pct)), null);

  useEffect(() => {
    invoke("set_ball_bounds", { width, height });
  }, [width, height]);

  const onPress = (e: MouseEvent, click: () => void) => {
    if (e.button !== 0) return;
    e.stopPropagation();
    press.current = { x: e.screenX, y: e.screenY, dragging: false, click };
  };
  const onRowDown = (e: MouseEvent) => {
    if (e.button === 0) getCurrentWindow().startDragging();
  };
  const onMove = (e: MouseEvent) => {
    const p = press.current;
    if (!p) return;
    if (e.buttons === 0) {
      press.current = null;
      return;
    }
    if (!p.dragging && Math.hypot(e.screenX - p.x, e.screenY - p.y) > DRAG_THRESHOLD) {
      p.dragging = true;
      getCurrentWindow().startDragging();
    }
  };
  const onUp = () => {
    const p = press.current;
    press.current = null;
    if (p && !p.dragging) p.click();
  };
  const onContext = (e: MouseEvent) => {
    e.preventDefault();
    const ball = (e.target as HTMLElement).closest(".agent-ball") as HTMLElement | null;
    const rect = ball?.getBoundingClientRect();
    invoke("toggle_panel", { left: rect?.left ?? 0, width: rect?.width ?? window.innerWidth });
  };

  return (
    <div className="ball-row" style={{ padding: ROW_PAD, gap: ROW_GAP }} onMouseDown={onRowDown} onMouseMove={onMove} onMouseUp={onUp} onContextMenu={onContext}>
      <div
        className={`ball-handle ${level(maxPct)} ${anyStalled ? "alert" : ""}`}
        style={{ width: HANDLE, height: HANDLE }}
        title={collapsed ? "点击展开 · 拖动移动" : "点击收起 · 拖动移动"}
        onMouseDown={(e) => onPress(e, toggleCollapsed)}
      >
        {collapsed ? "›" : "‹"}
      </div>
      {!collapsed && usage.length === 0 && (
        <div className="agent-ball" style={{ width: ballSize(0), height: ballSize(0) }} title="正在获取用量…">
          <div className="ball-core" style={{ width: CORE_R * 2, height: CORE_R * 2 }}>
            <span className="ball-letter">…</span>
          </div>
        </div>
      )}
      {!collapsed &&
        usage.map((u) => (
          <AgentBall key={u.id} u={u} icon={icons[u.id]} stalled={watch?.sessions.filter((s) => s.agent === u.id && (s.state === "stalled" || s.state === "stopped")) ?? []} onPress={onPress} />
        ))}
    </div>
  );
}
