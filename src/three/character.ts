import * as THREE from "three";

export type Action = "whip" | "slap" | "spank";
export type PoseName = "idle" | "stalled" | "ask" | "sulk" | "laugh" | `hit_${Action}`;
export type CharacterMode = "ball" | "stage";

/** Seconds into the act phase at which each blow lands. */
export const IMPACTS: Record<Action, number[]> = { whip: [0.9, 1.5], slap: [0.75], spank: [1.0, 1.45] };
export const ACT_DUR = 2.8;
/** Head center above the feet, in head radii. */
export const HEAD_Y = 2.8;

type Pair<T> = [T, T];
const SIDES = [1, -1] as const;

interface StageFace {
  eyesOpen: THREE.Group;
  eyesLaugh: THREE.Group;
  eyesWince: THREE.Group;
  pupils: Pair<THREE.Mesh>;
  brows: Pair<THREE.Group>;
  mouthIdle: THREE.Object3D;
  mouthAsk: THREE.Object3D;
  mouthShock: THREE.Object3D;
  mouthLaugh: THREE.Object3D;
  blush: Pair<THREE.Mesh>;
  sweats: Pair<THREE.Mesh>;
  halo: THREE.Mesh;
}

interface BallExtras {
  holo: THREE.Group;
  bubbles: THREE.Mesh[];
}

export interface Character {
  /** Placement group (caller sets position/scale). */
  root: THREE.Group;
  rig: THREE.Group;
  body: THREE.Group;
  neck: THREE.Group;
  head: THREE.Group;
  sh: Pair<THREE.Group>;
  el: Pair<THREE.Group>;
  hip: Pair<THREE.Group>;
  kn: Pair<THREE.Group>;
  cheek: THREE.Mesh;
  butt: THREE.Group;
  face?: StageFace;
  ball?: BallExtras;
  mats: { m: THREE.MeshStandardMaterial; base: THREE.Color }[];
  dispose(): void;
}

const HEAD_COLOR = "#252832";
const texCache = new Map<string, Promise<THREE.Texture>>();

/** Soft radial glow texture (blush cheeks, slap marks, sleep bubbles). */
function radialTex(inner: string, mid: string, outer: string, size = 128): THREE.CanvasTexture {
  const cv = document.createElement("canvas");
  cv.width = cv.height = size;
  const ctx = cv.getContext("2d")!;
  const g = ctx.createRadialGradient(size / 2, size / 2, 0, size / 2, size / 2, size / 2);
  g.addColorStop(0, inner);
  g.addColorStop(0.55, mid);
  g.addColorStop(1, outer);
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, size, size);
  const t = new THREE.CanvasTexture(cv);
  t.colorSpace = THREE.SRGBColorSpace;
  return t;
}

/** Tiny translucent holographic UI tablet texture matching the agent's neon color. */
function holoTex(color: string): THREE.CanvasTexture {
  const cv = document.createElement("canvas");
  cv.width = 160;
  cv.height = 112;
  const ctx = cv.getContext("2d")!;
  ctx.clearRect(0, 0, 160, 112);

  // Translucent neon panel body
  ctx.fillStyle = color;
  ctx.globalAlpha = 0.34;
  ctx.beginPath();
  ctx.roundRect(6, 6, 148, 100, 14);
  ctx.fill();

  // Crisp glowing border
  ctx.globalAlpha = 1.0;
  ctx.strokeStyle = color;
  ctx.lineWidth = 6;
  ctx.stroke();

  // Stylized code lines inside
  const lines = [
    [22, 26, 76],
    [22, 44, 112],
    [34, 62, 86],
    [22, 78, 98],
    [22, 92, 56],
  ];
  ctx.fillStyle = "#ffffff";
  for (const [x, y, w] of lines) {
    ctx.globalAlpha = 0.9;
    ctx.beginPath();
    ctx.roundRect(x, y, w, 7, 3.5);
    ctx.fill();
  }

  const t = new THREE.CanvasTexture(cv);
  t.colorSpace = THREE.SRGBColorSpace;
  return t;
}

/** Round face/badge texture: the app icon clipped to a crisp circle with subtle glossy depth. */
export function faceTexture(url: string | undefined, letter: string): Promise<THREE.Texture> {
  const key = url ?? `letter:${letter}`;
  let p = texCache.get(key);
  if (p) return p;
  p = new Promise<THREE.Texture>((resolve) => {
    const S = 256;
    const cv = document.createElement("canvas");
    cv.width = cv.height = S;
    const ctx = cv.getContext("2d")!;
    ctx.fillStyle = HEAD_COLOR;
    ctx.fillRect(0, 0, S, S);
    const done = () => {
      // Subtle top-left gloss & soft rim vignette so the icon integrates seamlessly on a 3D orb
      const gloss = ctx.createRadialGradient(S * 0.34, S * 0.26, 4, S * 0.45, S * 0.45, S * 0.56);
      gloss.addColorStop(0, "rgba(255,255,255,0.22)");
      gloss.addColorStop(0.45, "rgba(255,255,255,0.03)");
      gloss.addColorStop(0.85, "rgba(0,0,0,0)");
      gloss.addColorStop(1, "rgba(0,0,0,0.28)");
      ctx.fillStyle = gloss;
      ctx.fillRect(0, 0, S, S);

      const t = new THREE.CanvasTexture(cv);
      t.colorSpace = THREE.SRGBColorSpace;
      t.anisotropy = 4;
      resolve(t);
    };
    if (!url) {
      ctx.fillStyle = "#f2f2f7";
      ctx.font = "bold 148px -apple-system, sans-serif";
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(letter, S / 2, S / 2 + 8);
      return done();
    }
    const img = new Image();
    img.onload = () => {
      ctx.save();
      ctx.beginPath();
      ctx.arc(S / 2, S / 2, S / 2, 0, Math.PI * 2);
      ctx.clip();
      const d = S / (2 * 0.424);
      ctx.drawImage(img, (S - d) / 2, (S - d) / 2, d, d);
      ctx.restore();
      done();
    };
    img.onerror = done;
    img.src = url;
  });
  texCache.set(key, p);
  return p;
}

/** Front hemisphere with planar UVs, so the icon projects onto the face undistorted. */
function faceGeometry() {
  const g = new THREE.SphereGeometry(1.005, 44, 32, 0, Math.PI, 0, Math.PI);
  const pos = g.attributes.position;
  const uv = g.attributes.uv;
  for (let i = 0; i < pos.count; i++) uv.setXY(i, pos.getX(i) / 1.9 + 0.5, pos.getY(i) / 1.9 + 0.5);
  return g;
}

/** Plump Pixar pear/bean torso crafted via LatheGeometry (y: 0..1.08). */
function torsoGeometry(): THREE.LatheGeometry {
  const pts: THREE.Vector2[] = [];
  const N = 24;
  for (let i = 0; i <= N; i++) {
    const u = i / N;
    const y = u * 1.08;
    // Wider chubby Pixar bean belly tapering softly toward rounded shoulders
    const dome = Math.sin(u * Math.PI);
    const belly = 1 + 0.2 * Math.sin(Math.pow(1 - u, 1.3) * Math.PI);
    const r = Math.max(0.001, Math.pow(dome, 0.54) * 0.58 * belly);
    pts.push(new THREE.Vector2(r, y));
  }
  return new THREE.LatheGeometry(pts, 32);
}

/** Cartoon teardrop sweat drop geometry. */
function sweatGeometry(): THREE.LatheGeometry {
  const pts: THREE.Vector2[] = [];
  const N = 14;
  for (let i = 0; i <= N; i++) {
    const u = i / N;
    const y = (u - 0.5) * 0.34;
    const r = Math.max(0.001, Math.sin(u * Math.PI) * (1 - u * 0.72) * 0.11);
    pts.push(new THREE.Vector2(r, y));
  }
  return new THREE.LatheGeometry(pts, 14);
}

export function createCharacter(face: THREE.Texture, color: string, opts?: { mode?: CharacterMode; shadows?: boolean }): Character {
  const mode: CharacterMode = opts?.mode ?? "ball";
  const castShadow = !!opts?.shadows;

  const mats: Character["mats"] = [];
  const geos: THREE.BufferGeometry[] = [];
  const extraMats: THREE.Material[] = [];
  const extraTexs: THREE.Texture[] = [];

  const pbr = (params: THREE.MeshPhysicalMaterialParameters) => {
    const m = new THREE.MeshPhysicalMaterial(params);
    mats.push({ m, base: m.color.clone() });
    return m;
  };
  const extraMat = <T extends THREE.Material>(m: T): T => {
    extraMats.push(m);
    return m;
  };
  const mesh = (g: THREE.BufferGeometry, m: THREE.Material, shadow = castShadow) => {
    geos.push(g);
    const obj = new THREE.Mesh(g, m);
    if (shadow) obj.castShadow = true;
    return obj;
  };
  const group = (parent: THREE.Object3D, x: number, y: number, z = 0) => {
    const g = new THREE.Group();
    g.position.set(x, y, z);
    parent.add(g);
    return g;
  };

  // Rich saturated Pixar vinyl-toy materials
  const skin = pbr({ color, roughness: 0.38, metalness: 0.03, clearcoat: 0.24, clearcoatRoughness: 0.28 });
  const headVinyl = pbr({ color: HEAD_COLOR, roughness: 0.26, metalness: 0.08, clearcoat: 0.65, clearcoatRoughness: 0.2 });
  const pants = pbr({ color: "#282b34", roughness: 0.5, metalness: 0.04, clearcoat: 0.12, clearcoatRoughness: 0.42 });
  const glove = pbr({ color: "#f6f7fb", roughness: 0.34, metalness: 0.02, clearcoat: 0.18, clearcoatRoughness: 0.32 });
  const sole = pbr({ color: "#d5d8e2", roughness: 0.55, metalness: 0.02 });

  const root = new THREE.Group();
  const rig = group(root, 0, 0);
  const body = group(rig, 0, 0.88);
  const torso = mesh(torsoGeometry(), skin);
  body.add(torso);

  const neck = group(body, 0, 1.0);
  const head = group(neck, 0, 0.92);
  head.add(mesh(new THREE.SphereGeometry(1, 44, 32), headVinyl));

  // Soft radial blush/slap texture
  const slapTex = radialTex("rgba(255, 45, 95, 0.92)", "rgba(255, 65, 110, 0.55)", "rgba(255, 45, 95, 0)");
  extraTexs.push(slapTex);
  const markMat = extraMat(new THREE.MeshBasicMaterial({ map: slapTex, transparent: true, depthWrite: false }));

  // Slapped cheek mark (curved snugly onto cheek)
  const cheekDir = new THREE.Vector3(0.62, -0.26, 0.74).normalize();
  const cheek = mesh(new THREE.CircleGeometry(0.32, 24), markMat, false);
  cheek.position.copy(cheekDir).multiplyScalar(1.016);
  cheek.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), cheekDir);
  cheek.visible = false;
  head.add(cheek);

  // Spanked butt glow marks
  const butt = group(body, 0, 0.34, -0.64);
  butt.rotation.y = Math.PI;
  butt.visible = false;
  for (const s of SIDES) {
    const m = mesh(new THREE.CircleGeometry(0.2, 18), markMat, false);
    m.position.x = s * 0.19;
    butt.add(m);
  }

  let stageFace: StageFace | undefined;
  let ballExtras: BallExtras | undefined;

  if (mode === "ball") {
    // Crisp app icon on front hemisphere with restrained gloss so the icon stays razor-sharp
    const faceMat = pbr({ map: face, roughness: 0.38, metalness: 0.02, clearcoat: 0.32, clearcoatRoughness: 0.3 });
    head.add(mesh(faceGeometry(), faceMat, false));

    // Glowing holographic work tablet held in front during idle
    const holo = group(body, 0, 0.56, 0.98);
    holo.rotation.x = -0.26;
    const hTex = holoTex(color);
    extraTexs.push(hTex);
    const hMat = extraMat(new THREE.MeshBasicMaterial({ map: hTex, transparent: true, opacity: 0.96, side: THREE.DoubleSide, depthWrite: false }));
    holo.add(mesh(new THREE.PlaneGeometry(0.96, 0.66), hMat, false));

    // Rising glossy sleep bubbles shown when stalled
    const bubMat = extraMat(
      new THREE.MeshPhysicalMaterial({
        color: "#d8f0ff",
        roughness: 0.08,
        metalness: 0.05,
        clearcoat: 1.0,
        transparent: true,
        opacity: 0.72,
      }),
    );
    const bubbles: THREE.Mesh[] = [0.16, 0.12, 0.08].map((r) => {
      const b = mesh(new THREE.SphereGeometry(r, 16, 12), bubMat, false);
      b.visible = false;
      rig.add(b);
      return b;
    });
    ballExtras = { holo, bubbles };
  } else {
    // STAGE MODE: Full expressive Pixar 3D face on the glossy charcoal head + glowing app-icon chest emblem!
    const eyeWhite = extraMat(new THREE.MeshPhysicalMaterial({ color: "#ffffff", roughness: 0.18, clearcoat: 0.9, clearcoatRoughness: 0.1 }));
    const pupilDark = extraMat(new THREE.MeshPhysicalMaterial({ color: "#121318", roughness: 0.12, clearcoat: 1.0, clearcoatRoughness: 0.05 }));
    const catchWhite = extraMat(new THREE.MeshBasicMaterial({ color: "#ffffff" }));
    const browMat = extraMat(new THREE.MeshPhysicalMaterial({ color: "#4e5364", roughness: 0.35, clearcoat: 0.4 }));
    const mouthDark = extraMat(new THREE.MeshStandardMaterial({ color: "#150e14", roughness: 0.6 }));
    const tongueMat = extraMat(new THREE.MeshPhysicalMaterial({ color: "#ff6b8b", roughness: 0.3, clearcoat: 0.4 }));
    const teethMat = extraMat(new THREE.MeshStandardMaterial({ color: "#ffffff", roughness: 0.25 }));
    const winceMat = extraMat(new THREE.MeshStandardMaterial({ color: "#e5e8f2", roughness: 0.3 }));

    // 1. Big expressive Pixar eyes (snugly contoured to the front of the sphere)
    const eyesOpen = group(head, 0, 0.06, 0);
    const pupils = [] as unknown as Pair<THREE.Mesh>;
    SIDES.forEach((s, i) => {
      const eyeG = group(eyesOpen, s * 0.33, 0, 0.89);
      eyeG.rotation.y = s * 0.32;
      const sclera = mesh(new THREE.SphereGeometry(0.265, 24, 20), eyeWhite, false);
      sclera.scale.set(0.88, 1.12, 0.38);
      eyeG.add(sclera);

      const pupil = mesh(new THREE.SphereGeometry(0.14, 20, 16), pupilDark, false);
      pupil.scale.set(0.92, 1.06, 0.46);
      pupil.position.set(-s * 0.02, 0.0, 0.08);
      eyeG.add(pupil);
      pupils[i] = pupil;

      // Pixar dual catchlights on each pupil
      const glint1 = mesh(new THREE.SphereGeometry(0.044, 10, 8), catchWhite, false);
      glint1.position.set(-0.044, 0.054, 0.112);
      pupil.add(glint1);
      const glint2 = mesh(new THREE.SphereGeometry(0.022, 8, 6), catchWhite, false);
      glint2.position.set(0.042, -0.042, 0.108);
      pupil.add(glint2);
    });

    // 2. Joyous crescent laughing eyes (^ ^)
    const eyesLaugh = group(head, 0, 0.09, 0);
    eyesLaugh.visible = false;
    SIDES.forEach((s) => {
      const eg = group(eyesLaugh, s * 0.33, 0, 0.94);
      eg.rotation.y = s * 0.32;
      const arc = mesh(new THREE.TorusGeometry(0.185, 0.048, 12, 20, Math.PI), winceMat, false);
      arc.position.y = -0.04;
      eg.add(arc);
    });

    // 3. Wincing impact eyes (> <)
    const eyesWince = group(head, 0, 0.07, 0);
    eyesWince.visible = false;
    SIDES.forEach((s) => {
      const eg = group(eyesWince, s * 0.33, 0, 0.95);
      eg.rotation.y = s * 0.32;
      for (const dir of [1, -1]) {
        const bar = mesh(new THREE.CapsuleGeometry(0.042, 0.25, 4, 8), winceMat, false);
        bar.position.y = dir * 0.076;
        bar.rotation.z = -s * dir * 1.05;
        eg.add(bar);
      }
    });

    // 4. Sculpted curved eyebrows
    const brows = [] as unknown as Pair<THREE.Group>;
    SIDES.forEach((s, i) => {
      const bg = group(head, s * 0.34, 0.49, 0.84);
      bg.rotation.y = s * 0.3;
      const b = mesh(new THREE.CapsuleGeometry(0.05, 0.27, 6, 10), browMat, false);
      b.rotation.z = Math.PI / 2;
      bg.add(b);
      brows[i] = bg;
    });

    // 5. Dynamic 3D Mouths
    // 5a. Gentle smile (idle)
    const mouthIdle = group(head, 0, -0.26, 0.95);
    const smileArc = mesh(new THREE.TorusGeometry(0.14, 0.032, 10, 20, Math.PI), winceMat, false);
    smileArc.rotation.z = Math.PI;
    mouthIdle.add(smileArc);

    // 5b. Worried pleading frown (ask / sulk)
    const mouthAsk = group(head, 0, -0.34, 0.94);
    const frownArc = mesh(new THREE.TorusGeometry(0.14, 0.034, 10, 20, Math.PI * 0.85), winceMat, false);
    frownArc.rotation.z = Math.PI * 0.075;
    mouthAsk.add(frownArc);
    mouthAsk.visible = false;

    // 5c. Shocked open O mouth (hit)
    const mouthShock = group(head, 0, -0.32, 0.94);
    const oInner = mesh(new THREE.SphereGeometry(0.16, 18, 14), mouthDark, false);
    oInner.scale.set(0.88, 1.15, 0.35);
    mouthShock.add(oInner);
    const oRim = mesh(new THREE.TorusGeometry(0.155, 0.025, 10, 24), browMat, false);
    oRim.scale.set(0.88, 1.15, 1);
    oRim.position.z = 0.02;
    mouthShock.add(oRim);
    mouthShock.visible = false;

    // 5d. Big open joyous D-laugh mouth with white upper teeth + coral tongue!
    const mouthLaugh = group(head, 0, -0.26, 0.93);
    const laughBg = mesh(new THREE.CircleGeometry(0.28, 24, Math.PI, Math.PI), mouthDark, false);
    laughBg.position.y = 0.06;
    mouthLaugh.add(laughBg);
    const teeth = mesh(new THREE.BoxGeometry(0.46, 0.075, 0.04), teethMat, false);
    teeth.position.set(0, 0.03, 0.015);
    mouthLaugh.add(teeth);
    const tongue = mesh(new THREE.SphereGeometry(0.13, 16, 12), tongueMat, false);
    tongue.scale.set(1.15, 0.72, 0.35);
    tongue.position.set(0, -0.11, 0.025);
    mouthLaugh.add(tongue);
    mouthLaugh.visible = false;

    // 6. Soft rosy blush cheeks (for sulk / shy look)
    const softBlushTex = radialTex("rgba(255, 92, 132, 0.78)", "rgba(255, 108, 144, 0.38)", "rgba(255, 108, 144, 0)");
    extraTexs.push(softBlushTex);
    const blushMat = extraMat(new THREE.MeshBasicMaterial({ map: softBlushTex, transparent: true, depthWrite: false }));
    const blush = [] as unknown as Pair<THREE.Mesh>;
    SIDES.forEach((s, i) => {
      const dir = new THREE.Vector3(s * 0.56, -0.2, 0.8).normalize();
      const m = mesh(new THREE.CircleGeometry(0.22, 20), blushMat, false);
      m.position.copy(dir).multiplyScalar(1.014);
      m.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), dir);
      m.visible = false;
      head.add(m);
      blush[i] = m;
    });

    // 7. Cartoon glossy cyan-blue sweat drops (nervous / ask / sulk)
    const sweatMat = extraMat(
      new THREE.MeshPhysicalMaterial({
        color: "#6cd4ff",
        emissive: "#1b7fb8",
        emissiveIntensity: 0.3,
        roughness: 0.12,
        clearcoat: 1.0,
        transparent: true,
        opacity: 0.9,
      }),
    );
    const sweats = [] as unknown as Pair<THREE.Mesh>;
    SIDES.forEach((s, i) => {
      const sw = mesh(sweatGeometry(), sweatMat, false);
      sw.position.set(s * 1.12, 0.42, 0.25);
      sw.rotation.z = -s * 0.35;
      sw.visible = false;
      head.add(sw);
      sweats[i] = sw;
    });

    // 8. Glowing circular App Icon Chest Emblem mounted proudly on front of belly (zero clipping!)
    const badge = group(body, 0, 0.56, 0.67);
    badge.rotation.x = -0.14;
    const badgeBacking = extraMat(new THREE.MeshStandardMaterial({ color: "#1d2028", roughness: 0.4, metalness: 0.2 }));
    const rimMat = extraMat(new THREE.MeshStandardMaterial({ color: "#eef2ff", metalness: 0.65, roughness: 0.22, emissive: color, emissiveIntensity: 0.32 }));
    const puck = mesh(new THREE.CylinderGeometry(0.285, 0.29, 0.06, 32), badgeBacking, false);
    puck.rotation.x = Math.PI / 2;
    puck.position.z = -0.025;
    badge.add(puck);
    badge.add(mesh(new THREE.TorusGeometry(0.285, 0.036, 12, 32), rimMat, false));
    const badgeFaceMat = extraMat(new THREE.MeshBasicMaterial({ map: face }));
    const faceDisc = mesh(new THREE.CircleGeometry(0.27, 32), badgeFaceMat, false);
    faceDisc.position.z = 0.015;
    badge.add(faceDisc);

    // 9. Hovering glowing neon halo ring above the head (signature AgentUsage look!)
    const haloMat = extraMat(
      new THREE.MeshStandardMaterial({
        color,
        emissive: color,
        emissiveIntensity: 1.4,
        roughness: 0.2,
        transparent: true,
        opacity: 0.88,
      }),
    );
    const halo = mesh(new THREE.TorusGeometry(0.76, 0.042, 12, 48), haloMat, false);
    halo.rotation.x = Math.PI / 2 - 0.16;
    halo.position.set(0, 1.04, 0);
    head.add(halo);

    stageFace = { eyesOpen, eyesLaugh, eyesWince, pupils, brows, mouthIdle, mouthAsk, mouthShock, mouthLaugh, blush, sweats, halo };
  }

  // Sculpted plump cartoon limbs, Mickey-style white gloves, and chunky cartoon sneakers
  const sh = [] as unknown as Pair<THREE.Group>;
  const el = [] as unknown as Pair<THREE.Group>;
  const hip = [] as unknown as Pair<THREE.Group>;
  const kn = [] as unknown as Pair<THREE.Group>;

  SIDES.forEach((s, i) => {
    sh[i] = group(body, s * 0.58, 0.78);
    // Smooth shoulder cap so arm joins torso cleanly without hard seams
    sh[i].add(mesh(new THREE.SphereGeometry(0.17, 16, 12), skin));
    const upper = mesh(new THREE.CapsuleGeometry(0.145, 0.28, 6, 14), skin);
    upper.position.y = -0.21;
    sh[i].add(upper);

    el[i] = group(sh[i], 0, -0.43);
    const fore = mesh(new THREE.CapsuleGeometry(0.135, 0.26, 6, 14), skin);
    fore.position.y = -0.19;
    el[i].add(fore);

    // Sculpted white cartoon glove (ribbed cuff + plump palm + thumb + 3 soft fingers)
    const handG = group(el[i], 0, -0.42);
    const cuff = mesh(new THREE.TorusGeometry(0.13, 0.045, 10, 18), glove);
    cuff.rotation.x = Math.PI / 2;
    cuff.position.y = 0.08;
    handG.add(cuff);
    const palm = mesh(new THREE.SphereGeometry(0.17, 16, 14), glove);
    palm.scale.set(1.02, 0.94, 0.72);
    palm.position.y = -0.04;
    handG.add(palm);
    for (const f of [-0.085, 0, 0.085]) {
      const finger = mesh(new THREE.CapsuleGeometry(0.048, 0.1, 4, 8), glove);
      finger.position.set(f, -0.18, 0.01);
      finger.rotation.z = -f * 1.4;
      handG.add(finger);
    }
    const thumb = mesh(new THREE.CapsuleGeometry(0.052, 0.09, 4, 8), glove);
    thumb.position.set(-s * 0.15, -0.05, 0.05);
    thumb.rotation.z = s * 0.85;
    handG.add(thumb);

    // Plump legs & chunky white sneakers
    hip[i] = group(rig, s * 0.22, 0.9);
    const thigh = mesh(new THREE.CapsuleGeometry(0.155, 0.19, 6, 14), pants);
    thigh.position.y = -0.18;
    hip[i].add(thigh);

    kn[i] = group(hip[i], 0, -0.36);
    const shin = mesh(new THREE.CapsuleGeometry(0.142, 0.18, 6, 14), pants);
    shin.position.y = -0.17;
    kn[i].add(shin);

    const shoeG = group(kn[i], 0, -0.4, 0.08);
    const shoeTop = mesh(new THREE.SphereGeometry(0.21, 18, 14), glove);
    shoeTop.scale.set(1.05, 0.66, 1.45);
    shoeTop.position.y = 0.02;
    shoeG.add(shoeTop);
    const shoeSole = mesh(new THREE.CylinderGeometry(0.21, 0.22, 0.07, 18), sole);
    shoeSole.scale.set(1.05, 1, 1.42);
    shoeSole.position.y = -0.09;
    shoeG.add(shoeSole);
  });

  return {
    root,
    rig,
    body,
    neck,
    head,
    sh,
    el,
    hip,
    kn,
    cheek,
    butt,
    face: stageFace,
    ball: ballExtras,
    mats,
    dispose() {
      geos.forEach((g) => g.dispose());
      mats.forEach(({ m }) => m.dispose());
      extraMats.forEach((m) => m.dispose());
      extraTexs.forEach((t) => t.dispose());
    },
  };
}

const GRAY = new THREE.Color("#8a8a90");
export function setDim(c: Character, dim: boolean) {
  for (const { m, base } of c.mats) m.color.copy(base).lerp(GRAY, dim ? 0.72 : 0);
}

export function resetMarks(c: Character) {
  c.cheek.visible = false;
  c.butt.visible = false;
}

function reset(c: Character) {
  c.rig.position.set(0, 0, 0);
  c.rig.rotation.set(0, 0, 0);
  c.body.scale.set(1, 1, 1);
  c.body.position.set(0, 0.88, 0);
  for (const g of [c.body, c.neck, ...c.sh, ...c.el, ...c.hip, ...c.kn]) g.rotation.set(0, 0, 0);
  for (const { m } of c.mats) m.emissive.setRGB(0, 0, 0);
  if (c.face) {
    c.face.eyesOpen.visible = true;
    c.face.eyesOpen.scale.y = 1;
    c.face.eyesLaugh.visible = false;
    c.face.eyesWince.visible = false;
    c.face.mouthIdle.visible = false;
    c.face.mouthAsk.visible = false;
    c.face.mouthShock.visible = false;
    c.face.mouthLaugh.visible = false;
    c.face.blush.forEach((b) => (b.visible = false));
    c.face.sweats.forEach((sw) => (sw.visible = false));
    c.face.brows.forEach((b, i) => {
      b.position.y = 0.49;
      b.rotation.z = -SIDES[i] * 0.06;
    });
    c.face.pupils.forEach((p, i) => p.position.set(-SIDES[i] * 0.02, 0, 0.08));
  }
  if (c.ball) {
    c.ball.holo.visible = false;
    c.ball.bubbles.forEach((b) => (b.visible = false));
  }
}

const clamp01 = (x: number) => Math.min(1, Math.max(0, x));
const ease = (x: number) => {
  const v = clamp01(x);
  return v * v * (3 - 2 * v);
};
const decay = (t: number, k: number) => Math.exp(-k * Math.max(0, t));
const hop = (dt: number, h: number, d: number) => (dt >= 0 && dt < d ? h * Math.sin((dt / d) * Math.PI) : 0);
/** Time since the most recent impact (negative before the first one). */
const sinceImpact = (t: number, impacts: number[]) => {
  const past = impacts.filter((i) => t >= i);
  return past.length ? t - past[past.length - 1] : t - impacts[0];
};
const flash = (c: Character, k: number) => {
  for (const { m } of c.mats) m.emissive.setRGB(0.65 * k, 0.06 * k, 0.04 * k);
};

/**
 * Writes joint transforms & facial expressions for `pose` at `t` seconds since it began.
 * `side`: for stage bystanders (-1 = standing on left looking right, +1 = standing on right looking left).
 */
export function setPose(c: Character, pose: PoseName, t: number, side: -1 | 0 | 1 = 0) {
  reset(c);
  const { rig, body, neck, sh, el, hip, kn, face, ball } = c;

  // Gently animate the hovering neon halo on stage
  if (face) {
    face.halo.position.y = 1.05 + 0.045 * Math.sin(t * 2.6);
    face.halo.rotation.z = 0.09 * Math.sin(t * 1.4);
  }

  switch (pose) {
    case "idle": {
      body.scale.y = 1 + 0.026 * Math.sin(t * 2.2);
      body.scale.x = 1 - 0.014 * Math.sin(t * 2.2);
      if (ball) {
        // Working happily on the tiny glowing hologram tablet!
        ball.holo.visible = true;
        ball.holo.position.y = 0.56 + 0.04 * Math.sin(t * 3.1);
        SIDES.forEach((s, i) => {
          sh[i].rotation.x = -0.65 + 0.08 * Math.sin(t * 6 + i * Math.PI);
          sh[i].rotation.z = s * 0.22;
          el[i].rotation.x = -0.85 + 0.14 * Math.sin(t * 8 + i * 2.1);
        });
      } else {
        SIDES.forEach((s, i) => {
          sh[i].rotation.z = s * (0.16 + 0.05 * Math.sin(t * 1.5 + i));
          sh[i].rotation.x = 0.1 * Math.sin(t * 1.2 + i * Math.PI);
          el[i].rotation.x = -0.28;
        });
      }
      neck.rotation.z = 0.07 * Math.sin(t * 0.9);
      rig.rotation.y = 0.24 * Math.sin(t * 0.55);
      if (face) {
        face.mouthIdle.visible = true;
        // Occasional natural Pixar blink every ~3.6s
        const blink = t % 3.6;
        if (blink > 3.46) face.eyesOpen.scale.y = Math.max(0.08, Math.abs(Math.cos(((blink - 3.46) / 0.14) * Math.PI)));
      }
      break;
    }
    case "stalled":
    case "sulk": {
      body.scale.y = 1 + 0.018 * Math.sin(t * 1.2);
      body.rotation.x = 0.14;
      neck.rotation.x = 0.42;
      SIDES.forEach((s, i) => (sh[i].rotation.z = s * (0.06 + 0.03 * Math.sin(t + i))));
      if (pose === "stalled") {
        // Big lazy stretch & yawn every 5 seconds + rising translucent sleep bubbles!
        const ph = t % 5;
        if (ph < 1.5) {
          const k = Math.sin((ph / 1.5) * Math.PI);
          body.rotation.x = 0.14 - 0.34 * k;
          SIDES.forEach((s, i) => {
            sh[i].rotation.z = s * 2.65 * k;
            el[i].rotation.z = s * 0.55 * k;
          });
          neck.rotation.x = 0.42 - 0.92 * k;
        }
        if (ball) {
          ball.bubbles.forEach((b, idx) => {
            b.visible = true;
            const cycle = (t * 0.55 + idx * 0.33) % 1;
            b.position.set(0.75 + Math.sin(t * 2.4 + idx * 2) * 0.16 + idx * 0.18, HEAD_Y + 0.45 + cycle * 1.15, 0.35);
            const sc = Math.sin(cycle * Math.PI) * 1.05;
            b.scale.setScalar(Math.max(0.01, sc));
          });
        }
      } else {
        rig.position.x = 0.018 * Math.sin(t * 42) * decay(t, 2);
        if (face) {
          face.mouthAsk.visible = true;
          face.blush.forEach((b) => (b.visible = true));
          face.brows.forEach((b, i) => {
            b.position.y = 0.4;
            b.rotation.z = -SIDES[i] * 0.36;
          });
          face.pupils.forEach((p, i) => p.position.set(-SIDES[i] * 0.02, -0.04, 0.065));
          // Dripping blue cartoon sweat drop
          face.sweats[0].visible = true;
          face.sweats[0].position.y = 0.46 - (t % 1.2) * 0.22;
        }
      }
      break;
    }
    case "ask": {
      // Iconic innocent shrugging "Why are you hitting me?!" pose from whip-stage.jpg
      body.rotation.x = -0.06;
      SIDES.forEach((s, i) => {
        sh[i].rotation.z = s * (0.82 + 0.07 * Math.sin(t * 2.8));
        sh[i].rotation.x = -0.35;
        el[i].rotation.x = -1.15 + 0.14 * Math.sin(t * 3.2 + i);
        el[i].rotation.z = s * 0.35;
      });
      neck.rotation.z = 0.2 * Math.sin(t * 1.6);
      rig.position.y = 0.04 * Math.abs(Math.sin(t * 2.8));
      if (face) {
        face.mouthAsk.visible = true;
        // Heartbreaking puppy-dog eyebrows raised at the inner corners
        face.brows.forEach((b, i) => {
          b.position.y = 0.52 + 0.02 * Math.sin(t * 3);
          b.rotation.z = -SIDES[i] * 0.38;
        });
        // Worried eyes glancing slightly up at you
        face.pupils.forEach((p, i) => p.position.set(-SIDES[i] * 0.015 + 0.02 * Math.sin(t * 1.8), 0.04, 0.08));
        // Subtle nervous sweat drop
        face.sweats[0].visible = true;
        face.sweats[0].position.y = 0.48 - ((t * 0.5) % 0.35);
      }
      break;
    }
    case "laugh": {
      // Uproarious sideline laughter: clutch belly with one glove, point at the victim with the other!
      const w = 7.5;
      body.rotation.x = 0.44 * Math.sin(t * w) + 0.1;
      neck.rotation.x = -0.38 * Math.sin(t * w + 0.5) - 0.12;
      neck.rotation.z = 0.16 * Math.sin(t * 3.4);

      // Determine which arm points toward center victim (SIDES[0] = +1 right arm, SIDES[1] = -1 left arm)
      const pointIdx: number = side < 0 ? 0 : side > 0 ? 1 : -1;
      SIDES.forEach((s, i) => {
        if (i === pointIdx) {
          // Pointing enthusiastically toward the center victim!
          sh[i].rotation.x = -1.05 + 0.18 * Math.sin(t * w * 1.5);
          sh[i].rotation.z = s * 0.55;
          el[i].rotation.x = -0.35 + 0.15 * Math.sin(t * w * 1.5);
        } else {
          // Clutching belly in uncontrollable laughter!
          sh[i].rotation.x = -0.78;
          sh[i].rotation.z = s * 0.25;
          el[i].rotation.x = -1.75 + 0.22 * Math.sin(t * w * 2 + i);
          el[i].rotation.z = -s * 0.55;
        }
        hip[i].rotation.x = -0.22 - 0.14 * Math.sin(t * w);
        kn[i].rotation.x = 0.38 + 0.14 * Math.sin(t * w);
      });
      rig.position.y = 0.12 * Math.abs(Math.sin(t * w * 1.5));
      rig.rotation.y = 0.18 * Math.sin(t * 2.4);

      if (face) {
        face.eyesOpen.visible = false;
        face.eyesLaugh.visible = true;
        face.mouthLaugh.visible = true;
        face.mouthLaugh.scale.set(1 + 0.08 * Math.sin(t * w * 2), 1 + 0.14 * Math.abs(Math.sin(t * w)), 1);
        face.brows.forEach((b, i) => {
          b.position.y = 0.53 + 0.04 * Math.abs(Math.sin(t * w));
          b.rotation.z = -SIDES[i] * 0.14;
        });
      }
      break;
    }
    case "hit_whip": {
      const imp = IMPACTS.whip;
      const dt = sinceImpact(t, imp);
      if (dt < 0) {
        const e = ease(t / 0.5);
        neck.rotation.x = 0.25 * e;
        body.rotation.x = 0.15 * e;
        SIDES.forEach((s, i) => {
          sh[i].rotation.x = -1.9 * e;
          sh[i].rotation.z = s * 0.45 * e;
          el[i].rotation.x = -1.4 * e;
        });
        rig.position.x = 0.03 * Math.sin(t * 62);
        if (face) {
          face.mouthAsk.visible = true;
          face.brows.forEach((b, i) => (b.rotation.z = -SIDES[i] * 0.42));
          face.sweats.forEach((sw) => (sw.visible = true));
        }
        break;
      }
      const k = decay(dt, 4.8);
      flash(c, k);
      body.rotation.x = -0.68 * k * Math.cos(dt * 18);
      neck.rotation.x = -0.52 * k;
      rig.position.y = hop(dt, 0.85, 0.45);
      SIDES.forEach((s, i) => {
        sh[i].rotation.z = s * (0.55 + 1.45 * decay(dt, 4));
        sh[i].rotation.x = 0.8 * (1 - k);
        el[i].rotation.x = -0.6 * (1 - k);
        hip[i].rotation.x = -0.75 * k * (i ? 1 : 0.4);
        kn[i].rotation.x = 0.95 * k;
      });
      if (t > imp[imp.length - 1] + 0.5) rig.position.y = 0.26 * Math.abs(Math.sin(t * 9.5));
      if (face) {
        face.eyesOpen.visible = false;
        face.eyesWince.visible = true;
        face.mouthShock.visible = true;
        face.mouthShock.scale.setScalar(0.95 + 0.35 * k);
        face.blush.forEach((b) => (b.visible = true));
        face.brows.forEach((b, i) => {
          b.position.y = 0.46;
          b.rotation.z = -SIDES[i] * 0.44;
        });
      }
      break;
    }
    case "hit_slap": {
      const dt = sinceImpact(t, IMPACTS.slap);
      if (dt < 0) {
        rig.position.x = 0.024 * Math.sin(t * 54);
        SIDES.forEach((s, i) => {
          sh[i].rotation.z = s * 0.28;
          el[i].rotation.x = -0.55;
        });
        neck.rotation.x = -0.1;
        if (face) {
          face.mouthAsk.visible = true;
          face.brows.forEach((b, i) => (b.rotation.z = -SIDES[i] * 0.38));
          // Eyes glance nervously right toward the incoming giant spring-glove!
          face.pupils.forEach((p) => (p.position.x = 0.06));
          face.sweats[1].visible = true;
        }
        break;
      }
      c.cheek.visible = true;
      const k = decay(dt, 2.1);
      flash(c, decay(dt, 5.5));
      neck.rotation.y = -1.12 * k + 0.25 * Math.sin(dt * 18) * decay(dt, 4);
      neck.rotation.z = -0.52 * k;
      body.rotation.z = -0.32 * decay(dt, 3);
      rig.position.x = -0.56 * (1 - decay(dt, 8)) * k;
      sh[0].rotation.x = -2.15 * ease(dt / 0.38);
      el[0].rotation.x = -1.9 * ease(dt / 0.38);
      sh[1].rotation.z = -0.95 * k;
      if (face) {
        face.eyesOpen.visible = false;
        face.eyesWince.visible = true;
        face.mouthShock.visible = true;
        face.mouthShock.scale.setScalar(0.9 + 0.3 * k);
        face.brows.forEach((b, i) => (b.rotation.z = SIDES[i] * 0.48));
      }
      break;
    }
    case "hit_spank": {
      const imp = IMPACTS.spank;
      const turn = t < 2.2 ? ease(t / 0.5) : 1 - ease((t - 2.2) / 0.4);
      rig.rotation.y = Math.PI * turn;
      const dt = sinceImpact(t, imp);
      if (dt < 0) {
        body.rotation.x = 0.72 * ease((t - 0.3) / 0.4);
        neck.rotation.x = -0.42 * ease((t - 0.3) / 0.4);
        SIDES.forEach((s, i) => (sh[i].rotation.z = s * 0.32));
        if (face) {
          face.mouthAsk.visible = true;
          face.sweats.forEach((sw) => (sw.visible = true));
        }
        break;
      }
      c.butt.visible = true;
      const k = decay(dt, 4.8);
      flash(c, k);
      rig.position.y = hop(dt, 0.9, 0.45);
      body.rotation.x = 0.72 * (1 - ease(dt / 0.15)) - 0.38 * k;
      neck.rotation.x = -0.62 * k;
      SIDES.forEach((s, i) => {
        sh[i].rotation.x = 0.95 * ease(dt / 0.2);
        sh[i].rotation.z = s * 0.24;
        el[i].rotation.x = -0.75 * ease(dt / 0.2);
        kn[i].rotation.x = 1.05 * k;
      });
      if (t > imp[imp.length - 1] + 0.45) rig.position.y = 0.22 * Math.abs(Math.sin(t * 10));
      if (face) {
        face.eyesOpen.visible = false;
        face.eyesWince.visible = true;
        face.mouthShock.visible = true;
        face.blush.forEach((b) => (b.visible = true));
      }
      break;
    }
  }
}
