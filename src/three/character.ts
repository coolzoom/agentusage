import * as THREE from "three";

export type Action = "whip" | "slap" | "spank";
export type PoseName = "idle" | "stalled" | "ask" | "sulk" | "laugh" | `hit_${Action}`;

/** Seconds into the act phase at which each blow lands. */
export const IMPACTS: Record<Action, number[]> = { whip: [0.9, 1.5], slap: [0.75], spank: [1.0, 1.45] };
export const ACT_DUR = 2.8;
/** Head center above the feet, in head radii. */
export const HEAD_Y = 2.8;

type Pair<T> = [T, T];
const SIDES = [1, -1] as const;

export interface Character {
  /** Placement group (caller sets position/scale). */
  root: THREE.Group;
  rig: THREE.Group;
  body: THREE.Group;
  neck: THREE.Group;
  sh: Pair<THREE.Group>;
  el: Pair<THREE.Group>;
  hip: Pair<THREE.Group>;
  kn: Pair<THREE.Group>;
  cheek: THREE.Mesh;
  butt: THREE.Group;
  mats: { m: THREE.MeshToonMaterial; base: THREE.Color }[];
  dispose(): void;
}

const HEAD_COLOR = "#2a2a2e";
const texCache = new Map<string, Promise<THREE.Texture>>();

/** Round face texture: the app icon clipped to a circle like the old ball core, or a letter. */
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
      const t = new THREE.CanvasTexture(cv);
      t.colorSpace = THREE.SRGBColorSpace;
      t.anisotropy = 4;
      resolve(t);
    };
    if (!url) {
      ctx.fillStyle = "#f2f2f7";
      ctx.font = "bold 150px -apple-system, sans-serif";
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
  const g = new THREE.SphereGeometry(1.004, 40, 28, 0, Math.PI, 0, Math.PI);
  const pos = g.attributes.position;
  const uv = g.attributes.uv;
  for (let i = 0; i < pos.count; i++) uv.setXY(i, pos.getX(i) / 1.9 + 0.5, pos.getY(i) / 1.9 + 0.5);
  return g;
}

export function createCharacter(face: THREE.Texture, color: string): Character {
  const mats: Character["mats"] = [];
  const geos: THREE.BufferGeometry[] = [];
  const extra: THREE.Material[] = [];
  const toon = (opts: THREE.MeshToonMaterialParameters) => {
    const m = new THREE.MeshToonMaterial(opts);
    mats.push({ m, base: m.color.clone() });
    return m;
  };
  const mesh = (g: THREE.BufferGeometry, m: THREE.Material) => {
    geos.push(g);
    return new THREE.Mesh(g, m);
  };
  const group = (parent: THREE.Object3D, x: number, y: number, z = 0) => {
    const g = new THREE.Group();
    g.position.set(x, y, z);
    parent.add(g);
    return g;
  };
  const skin = toon({ color });
  const pants = toon({ color: "#34353c" });
  const glove = toon({ color: "#f4f4f6" });

  const root = new THREE.Group();
  const rig = group(root, 0, 0);
  const body = group(rig, 0, 1.0);
  const torso = mesh(new THREE.CapsuleGeometry(0.42, 0.45, 6, 16), skin);
  torso.position.y = 0.48;
  body.add(torso);
  const neck = group(body, 0, 0.98);
  const head = group(neck, 0, 0.82);
  head.add(mesh(new THREE.SphereGeometry(1, 40, 28), toon({ color: HEAD_COLOR })));
  head.add(mesh(faceGeometry(), toon({ map: face })));

  const markMat = new THREE.MeshBasicMaterial({ color: "#ff2d55", transparent: true, opacity: 0.8, depthWrite: false });
  extra.push(markMat);
  const cheekDir = new THREE.Vector3(0.62, -0.28, 0.73).normalize();
  const cheek = mesh(new THREE.CircleGeometry(0.24, 20), markMat);
  cheek.position.copy(cheekDir).multiplyScalar(1.012);
  cheek.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), cheekDir);
  cheek.visible = false;
  head.add(cheek);
  const butt = group(body, 0, 0.26, -0.44);
  butt.rotation.y = Math.PI;
  butt.visible = false;
  for (const s of SIDES) {
    const m = mesh(new THREE.CircleGeometry(0.15, 16), markMat);
    m.position.x = s * 0.17;
    butt.add(m);
  }

  const sh = [] as unknown as Pair<THREE.Group>;
  const el = [] as unknown as Pair<THREE.Group>;
  const hip = [] as unknown as Pair<THREE.Group>;
  const kn = [] as unknown as Pair<THREE.Group>;
  SIDES.forEach((s, i) => {
    sh[i] = group(body, s * 0.52, 0.78);
    const upper = mesh(new THREE.CapsuleGeometry(0.13, 0.3, 4, 10), skin);
    upper.position.y = -0.22;
    sh[i].add(upper);
    el[i] = group(sh[i], 0, -0.46);
    const fore = mesh(new THREE.CapsuleGeometry(0.12, 0.26, 4, 10), skin);
    fore.position.y = -0.2;
    el[i].add(fore);
    const hand = mesh(new THREE.SphereGeometry(0.17, 14, 10), glove);
    hand.position.y = -0.44;
    el[i].add(hand);

    hip[i] = group(rig, s * 0.21, 1.02);
    const thigh = mesh(new THREE.CapsuleGeometry(0.15, 0.25, 4, 10), pants);
    thigh.position.y = -0.2;
    hip[i].add(thigh);
    kn[i] = group(hip[i], 0, -0.45);
    const shin = mesh(new THREE.CapsuleGeometry(0.14, 0.22, 4, 10), pants);
    shin.position.y = -0.18;
    kn[i].add(shin);
    const foot = mesh(new THREE.SphereGeometry(0.2, 14, 10), glove);
    foot.scale.set(1, 0.6, 1.4);
    foot.position.set(0, -0.42, 0.08);
    kn[i].add(foot);
  });

  return {
    root, rig, body, neck, sh, el, hip, kn, cheek, butt, mats,
    dispose() {
      geos.forEach((g) => g.dispose());
      mats.forEach(({ m }) => m.dispose());
      extra.forEach((m) => m.dispose());
    },
  };
}

const GRAY = new THREE.Color("#8a8a90");
export function setDim(c: Character, dim: boolean) {
  for (const { m, base } of c.mats) m.color.copy(base).lerp(GRAY, dim ? 0.75 : 0);
}

export function resetMarks(c: Character) {
  c.cheek.visible = false;
  c.butt.visible = false;
}

function reset(c: Character) {
  c.rig.position.set(0, 0, 0);
  c.rig.rotation.set(0, 0, 0);
  c.body.scale.set(1, 1, 1);
  for (const g of [c.body, c.neck, ...c.sh, ...c.el, ...c.hip, ...c.kn]) g.rotation.set(0, 0, 0);
  c.body.position.y = 1.0;
  for (const { m } of c.mats) m.emissive.setRGB(0, 0, 0);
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
  for (const { m } of c.mats) m.emissive.setRGB(0.7 * k, 0.05 * k, 0.05 * k);
};

/** Writes joint transforms for `pose` at `t` seconds since it began. */
export function setPose(c: Character, pose: PoseName, t: number) {
  reset(c);
  const { rig, body, neck, sh, el, hip, kn } = c;
  switch (pose) {
    case "idle": {
      body.scale.y = 1 + 0.025 * Math.sin(t * 2);
      SIDES.forEach((s, i) => {
        sh[i].rotation.z = s * (0.15 + 0.05 * Math.sin(t * 1.5 + i));
        sh[i].rotation.x = 0.1 * Math.sin(t * 1.2 + i * Math.PI);
        el[i].rotation.x = -0.25;
      });
      neck.rotation.z = 0.07 * Math.sin(t * 0.8);
      rig.rotation.y = 0.3 * Math.sin(t * 0.5);
      break;
    }
    case "stalled":
    case "sulk": {
      body.scale.y = 1 + 0.015 * Math.sin(t * 1.2);
      body.rotation.x = 0.12;
      neck.rotation.x = 0.45;
      SIDES.forEach((s, i) => (sh[i].rotation.z = s * (0.05 + 0.03 * Math.sin(t + i))));
      if (pose === "stalled") {
        const ph = t % 5;
        if (ph < 1.4) {
          const k = Math.sin((ph / 1.4) * Math.PI);
          SIDES.forEach((s, i) => {
            sh[i].rotation.z = s * 2.7 * k;
            el[i].rotation.z = s * 0.6 * k;
          });
          neck.rotation.x = 0.45 - 0.95 * k;
        }
      } else {
        rig.position.x = 0.015 * Math.sin(t * 40) * decay(t, 2);
      }
      break;
    }
    case "ask": {
      body.rotation.x = -0.08;
      SIDES.forEach((s, i) => {
        sh[i].rotation.z = s * 0.7;
        sh[i].rotation.x = -0.4;
        el[i].rotation.x = -1.1 + 0.15 * Math.sin(t * 3 + i);
      });
      neck.rotation.z = 0.25 * Math.sin(t * 1.5);
      rig.position.y = 0.04 * Math.abs(Math.sin(t * 3));
      break;
    }
    case "laugh": {
      const w = 7;
      body.rotation.x = 0.5 * Math.sin(t * w);
      neck.rotation.x = -0.35 * Math.sin(t * w + 0.6);
      neck.rotation.z = 0.15 * Math.sin(t * 3);
      SIDES.forEach((s, i) => {
        sh[i].rotation.x = -0.7;
        sh[i].rotation.z = s * 0.35;
        el[i].rotation.x = -1.7 + 0.25 * Math.sin(t * w * 2 + i);
        hip[i].rotation.x = -0.2 - 0.12 * Math.sin(t * w);
        kn[i].rotation.x = 0.35 + 0.12 * Math.sin(t * w);
      });
      rig.position.y = 0.09 * Math.abs(Math.sin(t * w * 2));
      rig.rotation.y = 0.25 * Math.sin(t * 2);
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
        rig.position.x = 0.025 * Math.sin(t * 60);
        break;
      }
      const k = decay(dt, 5);
      flash(c, k);
      body.rotation.x = -0.65 * k * Math.cos(dt * 18);
      neck.rotation.x = -0.5 * k;
      rig.position.y = hop(dt, 0.7, 0.45);
      SIDES.forEach((s, i) => {
        sh[i].rotation.z = s * (0.5 + 1.4 * decay(dt, 4));
        sh[i].rotation.x = 0.8 * (1 - k);
        el[i].rotation.x = -0.6 * (1 - k);
        hip[i].rotation.x = -0.7 * k * (i ? 1 : 0.4);
        kn[i].rotation.x = 0.9 * k;
      });
      if (t > imp[imp.length - 1] + 0.5) rig.position.y = 0.25 * Math.abs(Math.sin(t * 9));
      break;
    }
    case "hit_slap": {
      const dt = sinceImpact(t, IMPACTS.slap);
      if (dt < 0) {
        rig.position.x = 0.02 * Math.sin(t * 50);
        SIDES.forEach((s, i) => {
          sh[i].rotation.z = s * 0.25;
          el[i].rotation.x = -0.5;
        });
        neck.rotation.x = -0.1;
        break;
      }
      c.cheek.visible = true;
      const k = decay(dt, 2.2);
      flash(c, decay(dt, 6));
      neck.rotation.y = -1.1 * k + 0.25 * Math.sin(dt * 18) * decay(dt, 4);
      neck.rotation.z = -0.5 * k;
      body.rotation.z = -0.3 * decay(dt, 3);
      rig.position.x = -0.5 * (1 - decay(dt, 8)) * k;
      sh[0].rotation.x = -2.1 * ease(dt / 0.4);
      el[0].rotation.x = -1.9 * ease(dt / 0.4);
      sh[1].rotation.z = -0.9 * k;
      break;
    }
    case "hit_spank": {
      const imp = IMPACTS.spank;
      const turn = t < 2.2 ? ease(t / 0.5) : 1 - ease((t - 2.2) / 0.4);
      rig.rotation.y = Math.PI * turn;
      const dt = sinceImpact(t, imp);
      if (dt < 0) {
        body.rotation.x = 0.7 * ease((t - 0.3) / 0.4);
        neck.rotation.x = -0.4 * ease((t - 0.3) / 0.4);
        SIDES.forEach((s, i) => (sh[i].rotation.z = s * 0.3));
        break;
      }
      c.butt.visible = true;
      const k = decay(dt, 5);
      flash(c, k);
      rig.position.y = hop(dt, 0.8, 0.45);
      body.rotation.x = 0.7 * (1 - ease(dt / 0.15)) - 0.35 * k;
      neck.rotation.x = -0.6 * k;
      SIDES.forEach((s, i) => {
        sh[i].rotation.x = 0.9 * ease(dt / 0.2);
        sh[i].rotation.z = s * 0.25;
        el[i].rotation.x = -0.7 * ease(dt / 0.2);
        kn[i].rotation.x = 1.0 * k;
      });
      if (t > imp[imp.length - 1] + 0.45) rig.position.y = 0.2 * Math.abs(Math.sin(t * 10));
      break;
    }
  }
}
