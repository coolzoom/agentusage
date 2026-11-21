import * as THREE from "three";

const clamp01 = (x: number) => Math.min(1, Math.max(0, x));
const ease = (x: number) => {
  const v = clamp01(x);
  return v * v * (3 - 2 * v);
};

/** 0 = wound back, 1 = landed, for a strike that lands at each of `impacts` (seconds). */
function strike(t: number, impacts: number[], wind: number, recoil: number) {
  for (const ti of impacts) {
    if (t < ti - wind) return 0;
    if (t < ti) return ease((t - (ti - wind)) / wind) ** 2;
    if (t < ti + recoil) return 1 - ease((t - ti) / recoil);
  }
  return 0;
}

/** A bullwhip swung from off-screen `from` so its tip cracks on `to`. */
export class Whip {
  group = new THREE.Group();
  private mat = new THREE.MeshToonMaterial({ color: "#6b3d1d" });
  private handleGeo = new THREE.CylinderGeometry(0.1, 0.14, 1.3, 10);
  private handleMat = new THREE.MeshToonMaterial({ color: "#2b1a0e" });
  private handle = new THREE.Mesh(this.handleGeo, this.handleMat);
  private lash: THREE.Mesh | null = null;

  constructor() {
    this.group.add(this.handle);
  }

  update(t: number, from: THREE.Vector3, to: THREE.Vector3, impacts: number[]) {
    const p = strike(t, impacts, 0.55, 0.4);
    const back = from.clone().add(new THREE.Vector3(-2, 5, -3));
    const tip = back.clone().lerp(to, p);
    const dir = tip.clone().sub(from);
    const len = dir.length();
    const side = new THREE.Vector3(0, 0, 1).cross(dir).normalize();
    const pts: THREE.Vector3[] = [];
    const N = 16;
    for (let i = 0; i < N; i++) {
      const u = i / (N - 1);
      const bow = Math.sin(u * Math.PI) * len * 0.22 * (1 - p * 0.8);
      const wave = Math.sin(u * 9 - t * 28) * 0.35 * u * (1 - p * 0.6);
      pts.push(from.clone().lerp(tip, u).addScaledVector(side, bow + wave));
    }
    this.lash?.geometry.dispose();
    if (this.lash) this.group.remove(this.lash);
    this.lash = new THREE.Mesh(new THREE.TubeGeometry(new THREE.CatmullRomCurve3(pts), 64, 0.06, 6), this.mat);
    this.group.add(this.lash);
    this.handle.position.copy(from).addScaledVector(dir.normalize(), -0.6);
    this.handle.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), dir);
  }

  dispose() {
    this.lash?.geometry.dispose();
    this.mat.dispose();
    this.handleGeo.dispose();
    this.handleMat.dispose();
  }
}

/** A giant cartoon palm that swoops in from `from` and smacks `to`. */
export class Hand {
  group = new THREE.Group();
  private geos: THREE.BufferGeometry[] = [];
  private mat = new THREE.MeshToonMaterial({ color: "#f3c7a6" });

  constructor() {
    const add = (g: THREE.BufferGeometry, x: number, y: number, rz = 0) => {
      this.geos.push(g);
      const m = new THREE.Mesh(g, this.mat);
      m.position.set(x, y, 0);
      m.rotation.z = rz;
      this.group.add(m);
    };
    add(new THREE.BoxGeometry(0.95, 1.0, 0.28), 0, 0);
    [-0.34, -0.11, 0.12, 0.35].forEach((x, i) => add(new THREE.CapsuleGeometry(0.11, i === 0 ? 0.4 : 0.52, 4, 8), x, 0.78 - (i === 0 ? 0.06 : 0)));
    add(new THREE.CapsuleGeometry(0.12, 0.42, 4, 8), 0.6, 0.05, -0.9);
  }

  /** `face`: direction the palm should face (towards the victim). */
  update(t: number, from: THREE.Vector3, to: THREE.Vector3, impacts: number[], face: THREE.Vector3) {
    const p = strike(t, impacts, 0.3, 0.35);
    this.group.position.copy(from).lerp(to, p);
    this.group.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), face.clone().normalize());
    this.group.rotateZ((1 - p) * 0.6);
    this.group.visible = t < impacts[impacts.length - 1] + 0.5;
  }

  dispose() {
    this.geos.forEach((g) => g.dispose());
    this.mat.dispose();
  }
}
