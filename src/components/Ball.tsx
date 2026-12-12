import { useEffect, useRef, useState, type MouseEvent, type RefObject } from "react";
import * as THREE from "three";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { ProviderUsage, WatchdogView, WatchedSession, WhipResult } from "../types";
import { AGENT_COLORS, countdown, flashOf, kindLabel, level, type Tone } from "../format";
import { HEAD_Y, createCharacter, faceTexture, setDim, setPose, type Character } from "../three/character";
import { attachStudioEnv, setupStudioRenderer } from "../three/studio";

const CORE_R = 22;
const RING_W = 4;
const GAP = 2;
const PAD = 3;
const ROW_GAP = 4;
const ROW_PAD = 2;
const DRAG_THRESHOLD = 3;
const HANDLE = 18;
const COLLAPSED_KEY = "ball-collapsed";
/** Head center to feet, in px. */
const BODY = Math.round(HEAD_Y * CORE_R) + 4;
const FPS = 24;

interface Ring {
  key: string;
  label: string;
  pct: number;
  resetsAt: string | null;
}

function ringsOf(u: ProviderUsage): Ring[] {
  return u.windows
    .filter((w) => w.used_percent != null)
    .map((w, i) => ({ key: `${u.id}:${i}`, label: w.label || kindLabel[w.kind], pct: Math.min(100, Math.max(0, w.used_percent!)), resetsAt: w.resets_at }));
}

const ringBox = (rings: number) => 2 * (CORE_R + GAP + rings * (RING_W + GAP) + PAD);
const slotH = (rings: number) => ringBox(rings) / 2 + BODY;

function AgentSlot({ u, stalled, slotRef, onPress }: { u: ProviderUsage; stalled: WatchedSession[]; slotRef: (el: HTMLDivElement | null) => void; onPress: (e: MouseEvent, click: () => void) => void }) {
  const [hover, setHover] = useState<Ring | null>(null);
  const [flash, setFlash] = useState<{ text: string; tone: Tone } | null>(null);

  useEffect(() => {
    const sub = listen<WhipResult>("whip-result", (e) => e.payload.agent === u.id && setFlash(flashOf(e.payload.result)));
    return () => void sub.then((f) => f());
  }, [u.id]);
  useEffect(() => {
    if (!flash) return;
    const t = setTimeout(() => setFlash(null), 2500);
    return () => clearTimeout(t);
  }, [flash]);

  const rings = ringsOf(u);
  const size = ringBox(rings.length);
  const c = size / 2;
  const lines = rings.map((r) => `${r.label} ${r.pct.toFixed(0)}%${r.resetsAt ? `（${countdown(r.resetsAt, Date.now())}后重置）` : ""}`);
  const statusMsg = u.status.type === "ok" ? null : u.status.message;
  const tip = [u.name, ...lines, statusMsg, stalled.length ? `${stalled.length} 个会话停下了` : null, "左键鞭策 · 拖动移动 · 右键面板"].filter(Boolean).join("\n");
  const overlay = flash?.text ?? (hover ? `${hover.pct.toFixed(0)}%` : null);
  const head = { left: c - CORE_R, top: c - CORE_R, width: CORE_R * 2, height: CORE_R * 2 };

  return (
    <div ref={slotRef} className="agent-slot" style={{ width: size, height: slotH(rings.length) }} title={tip} data-agent={u.id} onMouseDown={(e) => onPress(e, () => invoke("start_whip", { agent: u.id }))}>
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
      {overlay && <span className={`ball-overlay ${flash ? `flash-${flash.tone}` : ""}`} style={head}>{overlay}</span>}
      {stalled.length > 0 && !overlay && <span className="ball-badge" style={{ left: c + CORE_R - 12, top: c - CORE_R - 2 }}>{stalled.length}</span>}
    </div>
  );
}

interface Actor {
  c: Character;
  stalled: boolean;
  phase: number;
}

/** One WebGL canvas behind the whole row; each character stands in its slot (1 world unit = 1 CSS px). */
function useRowScene(canvas: RefObject<HTMLCanvasElement | null>, row: RefObject<HTMLDivElement | null>, slots: RefObject<Map<string, HTMLDivElement>>, active: boolean) {
  const scene = useRef<{ renderer: THREE.WebGLRenderer; scene: THREE.Scene; camera: THREE.OrthographicCamera; actors: Map<string, Actor> } | null>(null);

  useEffect(() => {
    const renderer = new THREE.WebGLRenderer({ canvas: canvas.current!, alpha: true, antialias: true });
    setupStudioRenderer(renderer);
    const s = new THREE.Scene();
    const disposeEnv = attachStudioEnv(renderer, s, 0.55);
    s.add(new THREE.HemisphereLight(0xeef4ff, 0x3b3f52, 0.85));
    const key = new THREE.DirectionalLight(0xfff7ea, 1.25);
    key.position.set(1.2, 2.2, 3.2);
    s.add(key);
    const rim = new THREE.DirectionalLight(0x9ecaff, 1.35);
    rim.position.set(-1.8, 1.5, -2.6);
    s.add(rim);
    const camera = new THREE.OrthographicCamera(0, 1, 0, -1, 1, 400);
    camera.position.z = 200;
    scene.current = { renderer, scene: s, camera, actors: new Map() };
    return () => {
      scene.current?.actors.forEach((a) => a.c.dispose());
      disposeEnv();
      renderer.dispose();
      scene.current = null;
    };
  }, [canvas]);

  useEffect(() => {
    if (!active) return;
    let raf = 0;
    let last = 0;
    const t0 = performance.now();
    const frame = (now: number) => {
      raf = requestAnimationFrame(frame);
      const sc = scene.current;
      if (!sc || document.hidden || now - last < 1000 / FPS) return;
      last = now;
      const rowEl = row.current!;
      const w = rowEl.clientWidth;
      const h = rowEl.clientHeight;
      const size = sc.renderer.getSize(new THREE.Vector2());
      if (size.x !== w || size.y !== h) {
        sc.renderer.setSize(w, h, false);
        Object.assign(sc.camera, { right: w, bottom: -h });
        sc.camera.updateProjectionMatrix();
      }
      const rr = rowEl.getBoundingClientRect();
      const t = (now - t0) / 1000;
      sc.actors.forEach((a, id) => {
        const el = slots.current.get(id);
        a.c.root.visible = !!el;
        if (!el) return;
        const r = el.getBoundingClientRect();
        const headY = r.top - rr.top + r.width / 2;
        a.c.root.position.set(r.left - rr.left + r.width / 2, -(headY + HEAD_Y * CORE_R), 0);
        setPose(a.c, a.stalled ? "stalled" : "idle", t + a.phase);
      });
      sc.renderer.render(sc.scene, sc.camera);
    };
    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  }, [active, row, slots]);

  return scene;
}

export function Ball() {
  const [usage, setUsage] = useState<ProviderUsage[]>([]);
  const [watch, setWatch] = useState<WatchdogView | null>(null);
  const [icons, setIcons] = useState<Record<string, string>>({});
  const [, setBuilt] = useState(0);
  const [collapsed, setCollapsed] = useState(() => localStorage.getItem(COLLAPSED_KEY) === "1");
  const press = useRef<{ x: number; y: number; dragging: boolean; click: () => void } | null>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const rowRef = useRef<HTMLDivElement>(null);
  const slots = useRef(new Map<string, HTMLDivElement>());
  const scene = useRowScene(canvasRef, rowRef, slots, !collapsed && usage.length > 0);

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

  const stalledOf = (id: string) => watch?.sessions.filter((s) => s.agent === id && (s.state === "stalled" || s.state === "stopped")) ?? [];

  // (Re)build characters when the agent set or icons change.
  useEffect(() => {
    let cancelled = false;
    const sc = scene.current;
    if (!sc) return;
    const ids = idsKey ? idsKey.split(",") : [];
    Promise.all(ids.map((id) => faceTexture(icons[id], usage.find((u) => u.id === id)?.name.slice(0, 1) ?? "?"))).then((texs) => {
      if (cancelled) return;
      sc.actors.forEach((a) => {
        sc.scene.remove(a.c.root);
        a.c.dispose();
      });
      sc.actors.clear();
      ids.forEach((id, i) => {
        const c = createCharacter(texs[i], AGENT_COLORS[id] ?? "#6b7280", { mode: "ball" });
        c.root.scale.setScalar(CORE_R);
        sc.scene.add(c.root);
        sc.actors.set(id, { c, stalled: false, phase: i * 1.7 });
      });
      setBuilt((n) => n + 1);
    });
    return () => {
      cancelled = true;
    };
  }, [idsKey, icons, scene]);

  useEffect(() => {
    scene.current?.actors.forEach((a, id) => {
      const u = usage.find((x) => x.id === id);
      a.stalled = stalledOf(id).length > 0;
      setDim(a.c, !!u && u.status.type !== "ok" && u.status.type !== "stale");
    });
  });

  const heights = usage.map((u) => slotH(ringsOf(u).length));
  const widths = usage.map((u) => ringBox(ringsOf(u).length));
  const slotsWidth = widths.length ? widths.reduce((a, b) => a + b, 0) + ROW_GAP * (widths.length - 1) : ringBox(0);
  const width = collapsed ? HANDLE + ROW_PAD * 2 : HANDLE + ROW_GAP + slotsWidth + ROW_PAD * 2;
  const height = collapsed ? HANDLE + ROW_PAD * 2 : (heights.length ? Math.max(...heights) : ringBox(0)) + ROW_PAD * 2;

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
    const slot = (e.target as Element).closest(".agent-slot") as HTMLElement | null;
    const rect = slot?.getBoundingClientRect();
    invoke("toggle_panel", { left: rect?.left ?? 0, width: rect?.width ?? window.innerWidth });
  };

  return (
    <div ref={rowRef} className="ball-row" style={{ padding: ROW_PAD, gap: ROW_GAP }} onMouseDown={onRowDown} onMouseMove={onMove} onMouseUp={onUp} onContextMenu={onContext}>
      <canvas ref={canvasRef} className="ball-canvas" style={{ display: collapsed ? "none" : undefined }} />
      <div
        className={`ball-handle ${level(maxPct)} ${anyStalled ? "alert" : ""}`}
        style={{ width: HANDLE, height: HANDLE }}
        title={collapsed ? "点击展开 · 拖动移动" : "点击收起 · 拖动移动"}
        onMouseDown={(e) => onPress(e, toggleCollapsed)}
      >
        {collapsed ? "›" : "‹"}
      </div>
      {!collapsed && usage.length === 0 && (
        <div className="agent-slot loading" style={{ width: ringBox(0), height: ringBox(0) }} title="正在获取用量…">
          …
        </div>
      )}
      {!collapsed &&
        usage.map((u) => (
          <AgentSlot
            key={u.id}
            u={u}
            stalled={stalledOf(u.id)}
            onPress={onPress}
            slotRef={(el) => {
              if (el) slots.current.set(u.id, el);
              else slots.current.delete(u.id);
            }}
          />
        ))}
    </div>
  );
}
