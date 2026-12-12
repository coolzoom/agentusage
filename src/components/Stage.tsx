import { useEffect, useRef, useState } from "react";
import * as THREE from "three";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { BallNudge, ProviderUsage, WhipAction, WhipStart } from "../types";
import { AGENT_COLORS, WHIP_REASONS, flashOf } from "../format";
import { ACT_DUR, HEAD_Y, IMPACTS, createCharacter, faceTexture, resetMarks, setPose, type Character } from "../three/character";
import { Hand, ImpactFX, Whip } from "../three/props";
import { attachStudioEnv, createTheaterStage, setupStudioRenderer, type TheaterProps } from "../three/studio";

type Phase = "ask" | "act" | "result";
const RESULT_HOLD = 1.45;
const TARGET_SCALE = 1.65;
const BYSTANDER_SCALE = 1.08;
const DECK_Y = -1.6;
const FOV = 34;
const CAM_Z = 21.5;
const HA = ["哈哈哈", "哈哈", "噗哈哈", "笑死", "hhh"];

interface Show {
  req: WhipStart;
  target: Character;
  others: { c: Character; phase: number; side: -1 | 1 }[];
  theater: TheaterProps;
  whip: Whip | null;
  hand: Hand | null;
  fx: ImpactFX;
  phase: Phase;
  phaseAt: number;
  lastT: number;
  lastImpactAt: number;
}

const v3 = (x: number, y: number, z: number) => new THREE.Vector3(x, y, z);

function toScreen(p: THREE.Vector3, cam: THREE.Camera, w: number, h: number) {
  const v = p.clone().project(cam);
  return { x: ((v.x + 1) / 2) * w, y: ((1 - v.y) / 2) * h };
}

export function Stage() {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const bubbleRef = useRef<HTMLDivElement>(null);
  const haRefs = useRef<(HTMLSpanElement | null)[]>([]);
  const three = useRef<{ renderer: THREE.WebGLRenderer; scene: THREE.Scene; camera: THREE.PerspectiveCamera; disposeEnv: () => void } | null>(null);
  const show = useRef<Show | null>(null);
  const loading = useRef(false);
  const [phase, setPhase] = useState<Phase | null>(null);
  const [others, setOthers] = useState(0);
  const [result, setResult] = useState<string | null>(null);
  const [hits, setHits] = useState(0);

  const finish = () => {
    const s = show.current;
    const t = three.current;
    show.current = null;
    setPhase(null);
    setResult(null);
    if (s && t) {
      for (const c of [s.target, ...s.others.map((o) => o.c)]) {
        t.scene.remove(c.root);
        c.dispose();
      }
      t.scene.remove(s.theater.group);
      s.theater.dispose();
      t.scene.remove(s.fx.group);
      s.fx.dispose();
      for (const p of [s.whip, s.hand]) {
        if (!p) continue;
        t.scene.remove(p.group);
        p.dispose();
      }
      t.renderer.clear();
    }
    invoke("end_whip");
  };

  useEffect(() => {
    const renderer = new THREE.WebGLRenderer({ canvas: canvasRef.current!, alpha: true, antialias: true });
    setupStudioRenderer(renderer, { shadows: true });
    const scene = new THREE.Scene();
    const disposeEnv = attachStudioEnv(renderer, scene, 0.52);

    // Studio 3-point + cool rim + overhead golden shadow-casting theater spotlight
    scene.add(new THREE.HemisphereLight(0xdbe8ff, 0x3b2a1e, 0.65));
    const key = new THREE.DirectionalLight(0xfff4e0, 0.95);
    key.position.set(-4, 7, 10);
    scene.add(key);

    const rim = new THREE.DirectionalLight(0xaad0ff, 1.45);
    rim.position.set(0, 8, -9);
    scene.add(rim);

    const spot = new THREE.SpotLight(0xffe2a2, 155, 44, 0.48, 0.58, 1.35);
    spot.position.set(0, 15.5, 4.5);
    spot.target.position.set(0, DECK_Y, 1.35);
    spot.castShadow = true;
    spot.shadow.mapSize.set(1024, 1024);
    spot.shadow.camera.near = 4;
    spot.shadow.camera.far = 30;
    spot.shadow.bias = -0.0005;
    spot.shadow.radius = 4;
    scene.add(spot, spot.target);

    const camera = new THREE.PerspectiveCamera(FOV, 1, 0.1, 200);
    camera.position.set(0, 3.6, CAM_Z);
    camera.lookAt(0, 1.9, 0.4);
    three.current = { renderer, scene, camera, disposeEnv };
    return () => {
      disposeEnv();
      renderer.dispose();
      three.current = null;
    };
  }, []);

  useEffect(() => {
    const sub = listen<WhipStart>("whip-start", async (e) => {
      const t = three.current;
      if (!t || show.current || loading.current) return;
      loading.current = true;
      try {
        await build(t, e.payload);
      } finally {
        loading.current = false;
      }
    });
    return () => void sub.then((f) => f());
  }, []);

  const build = async (t: NonNullable<typeof three.current>, req: WhipStart) => {
    const usage = await invoke<ProviderUsage[]>("get_usage");
    const icons = await invoke<Record<string, string>>("agent_icons", { ids: usage.map((u) => u.id) });
    const tex = (u: ProviderUsage) => faceTexture(icons[u.id], u.name.slice(0, 1));
    const target = usage.find((u) => u.id === req.agent);
    if (!target) return invoke("end_whip");
    const rest = usage.filter((u) => u !== target);

    const w = window.innerWidth;
    const h = window.innerHeight;
    t.renderer.setSize(w, h, false);
    t.camera.aspect = w / h;
    t.camera.updateProjectionMatrix();

    // Size the floating wooden theater deck cleanly to fit the monitor aspect & squad count
    const halfVis = Math.tan(((FOV / 2) * Math.PI) / 180) * (CAM_Z + 0.8) * t.camera.aspect;
    const deckW = Math.min(Math.max(13.5, halfVis * 1.52), 20.5);
    const theater = createTheaterStage(DECK_Y, deckW, 7.6);
    t.scene.add(theater.group);

    const tc = createCharacter(await tex(target), AGENT_COLORS[target.id] ?? "#6b7280", { mode: "stage", shadows: true });
    resetMarks(tc);
    tc.root.scale.setScalar(TARGET_SCALE);
    tc.root.position.set(0, DECK_Y, 1.35);
    t.scene.add(tc.root);

    const perSide = Math.ceil(rest.length / 2);
    const maxSpan = deckW / 2 - 1.15;
    const spacing = perSide ? Math.min(2.55, (maxSpan - 3.35) / perSide) : 0;
    const os = await Promise.all(
      rest.map(async (u, i) => {
        const c = createCharacter(await tex(u), AGENT_COLORS[u.id] ?? "#6b7280", { mode: "stage", shadows: true });
        const side: -1 | 1 = i % 2 ? -1 : 1;
        const k = Math.floor(i / 2);
        c.root.scale.setScalar(BYSTANDER_SCALE);
        c.root.position.set(side * (3.35 + spacing * (k + 0.5)), DECK_Y, -0.85 - k * 0.25);
        c.root.rotation.y = -side * 0.42;
        t.scene.add(c.root);
        return { c, phase: i * 0.37, side };
      }),
    );

    const action: WhipAction = req.action;
    let whip: Whip | null = null;
    let hand: Hand | null = null;
    if (action === "whip") {
      whip = new Whip();
      whip.group.visible = false;
      t.scene.add(whip.group);
    } else {
      hand = new Hand();
      hand.group.visible = false;
      t.scene.add(hand.group);
    }
    const fx = new ImpactFX();
    t.scene.add(fx.group);

    show.current = { req, target: tc, others: os, theater, whip, hand, fx, phase: "ask", phaseAt: performance.now(), lastT: 0, lastImpactAt: -10 };
    setHits(0);
    setOthers(os.length);
    setPhase("ask");
  };

  const running = phase !== null;
  useEffect(() => {
    if (!running) return;
    let raf = 0;
    const frame = (now: number) => {
      raf = requestAnimationFrame(frame);
      const s = show.current;
      const th = three.current;
      if (!s || !th) return;
      const nowSec = now / 1000;
      const t = (now - s.phaseAt) / 1000;
      const action = s.req.action;
      const impacts = IMPACTS[action];
      s.theater.update(nowSec);
      s.fx.update(nowSec);

      if (s.phase === "ask") {
        setPose(s.target, "ask", t);
        s.others.forEach((o) => setPose(o.c, "idle", t + o.phase, o.side));
      } else {
        const at = s.phase === "act" ? t : ACT_DUR + t;
        setPose(s.target, s.phase === "act" ? `hit_${action}` : "sulk", t);
        s.others.forEach((o) => setPose(o.c, at < impacts[0] ? "idle" : "laugh", at - impacts[0] + o.phase, o.side));
        if (s.phase === "act") {
          const root = s.target.root;
          const hitLocal = action === "whip" ? v3(0, 1.75, 1.25) : action === "slap" ? v3(0.95, HEAD_Y - 0.1, 1.2) : v3(0.1, 1.25, 1.25);
          if (impacts.some((i) => s.lastT < i && t >= i)) {
            setHits((n) => n + 1);
            s.lastImpactAt = nowSec;
            s.fx.trigger(root.localToWorld(hitLocal.clone()), nowSec);
          }
          s.lastT = t;
          if (s.whip) {
            s.whip.group.visible = t < impacts[impacts.length - 1] + 0.55;
            s.whip.update(t, v3(-8.2, 6.2, 4.0), root.localToWorld(v3(0, 1.75, 0.85)), impacts);
          }
          if (s.hand && action === "slap") {
            s.hand.update(t, root.localToWorld(v3(5.6, HEAD_Y + 0.15, 2.2)), root.localToWorld(v3(1.15, HEAD_Y - 0.12, 0.88)), impacts, v3(-0.74, 0.05, 0.67));
          }
          if (s.hand && action === "spank") {
            s.hand.update(t, root.localToWorld(v3(4.2, 3.8, 4.2)), root.localToWorld(v3(0.12, 1.25, 1.05)), impacts, v3(-0.5, -0.35, -0.78));
          }
          if (t >= ACT_DUR) {
            s.phase = "result";
            s.phaseAt = now;
            setPhase("result");
          }
        } else if (t >= RESULT_HOLD) {
          finish();
          return;
        }
      }

      // Subtle dynamic camera dolly + 3D recoil shake on impact
      const dolly = s.phase === "act" ? Math.min(1, t * 1.8) * 1.15 : s.phase === "result" ? 1.15 * Math.max(0, 1 - t) : 0;
      const sinceHit = nowSec - s.lastImpactAt;
      const shakeAmp = sinceHit >= 0 && sinceHit < 0.35 ? Math.exp(-9 * sinceHit) * 0.42 : 0;
      th.camera.position.set(
        shakeAmp * Math.sin(sinceHit * 85),
        3.6 - dolly * 0.25 + shakeAmp * Math.cos(sinceHit * 70) * 0.6,
        CAM_Z - dolly,
      );
      th.camera.lookAt(0, 1.9, 0.4);

      const w = window.innerWidth;
      const h = window.innerHeight;
      const top = toScreen(s.target.root.localToWorld(v3(0, HEAD_Y + 1.38, 0)), th.camera, w, h);
      if (bubbleRef.current) bubbleRef.current.style.transform = `translate(${top.x}px, ${top.y}px)`;
      s.others.forEach((o, i) => {
        const el = haRefs.current[i];
        if (!el) return;
        const p = toScreen(o.c.root.localToWorld(v3(0, HEAD_Y + 1.45, 0)), th.camera, w, h);
        const laughing = s.phase !== "ask" && (s.phase === "result" || t >= impacts[0]);
        el.style.opacity = laughing ? "1" : "0";
        el.style.transform = `translate(${p.x}px, ${p.y - 6 * Math.abs(Math.sin(now / 90 + i))}px) rotate(${8 * Math.sin(now / 120 + i)}deg)`;
      });
      th.renderer.render(th.scene, th.camera);
    };
    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  }, [running]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (show.current?.phase !== "ask") return;
      if (e.key === "Escape") finish();
      const r = WHIP_REASONS[Number(e.key) - 1];
      if (r) pick(r[0]);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const pick = (reason: string) => {
    const s = show.current;
    if (!s || s.phase !== "ask") return;
    s.phase = "act";
    s.phaseAt = performance.now();
    s.lastT = 0;
    setPhase("act");
    invoke<BallNudge>("ball_nudge", { agent: s.req.agent, action: s.req.action, reason })
      .then((r) => flashOf(r).text)
      .catch(() => "失败")
      .then((text) => {
        if (show.current === s) setResult(text);
      });
  };

  return (
    <div className={`stage ${phase ? "on" : ""}`} onMouseDown={(e) => e.target === e.currentTarget && phase === "ask" && finish()}>
      <canvas ref={canvasRef} className={`stage-canvas ${hits ? `shake-${hits % 2}` : ""}`} />
      {phase && hits > 0 && phase === "act" && <div key={`f${hits}`} className="stage-flash" />}
      {phase === "act" && hits > 0 && (
        <div key={`p${hits}`} className="stage-pa">
          啪！
        </div>
      )}
      {phase && (
        <div ref={bubbleRef} className="stage-bubble-anchor">
          {phase === "ask" ? (
            <div className="stage-bubble">
              <div className="stage-q">为什么打我？</div>
              <div className="stage-reasons">
                {WHIP_REASONS.map(([id, label], i) => (
                  <button key={id} onClick={() => pick(id)}>
                    {i + 1}. {label}
                  </button>
                ))}
              </div>
              <button className="stage-cancel" onClick={finish}>
                算了（Esc）
              </button>
            </div>
          ) : phase === "act" ? (
            <div className="stage-bubble small">呜呜…</div>
          ) : (
            <div className="stage-bubble small">{result ?? "鞭策中…"}</div>
          )}
        </div>
      )}
      {phase &&
        Array.from({ length: others }, (_, i) => (
          <span key={i} ref={(el) => void (haRefs.current[i] = el)} className="stage-ha">
            {HA[i % HA.length]}
          </span>
        ))}
    </div>
  );
}
