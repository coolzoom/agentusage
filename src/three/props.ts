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

/** Tapered TubeGeometry along a 3D curve (thick at start, slender at tip). */
function taperedTube(curve: THREE.CatmullRomCurve3, tubularSegments: number, rStart: number, rEnd: number, radialSegments = 8): THREE.BufferGeometry {
  const frames = curve.computeFrenetFrames(tubularSegments, false);
  const positions: number[] = [];
  const normals: number[] = [];
  const uvs: number[] = [];
  const indices: number[] = [];
  const P = new THREE.Vector3();
  const N = new THREE.Vector3();
  const v = new THREE.Vector3();

  for (let i = 0; i <= tubularSegments; i++) {
    const u = i / tubularSegments;
    curve.getPointAt(u, P);
    const radius = rStart * Math.pow(1 - u, 0.72) + rEnd * u;
    const normal = frames.normals[i];
    const binormal = frames.binormals[i];
    for (let j = 0; j <= radialSegments; j++) {
      const theta = (j / radialSegments) * Math.PI * 2;
      const sin = Math.sin(theta);
      const cos = -Math.cos(theta);
      N.set(cos * normal.x + sin * binormal.x, cos * normal.y + sin * binormal.y, cos * normal.z + sin * binormal.z).normalize();
      v.copy(P).addScaledVector(N, radius);
      positions.push(v.x, v.y, v.z);
      normals.push(N.x, N.y, N.z);
      uvs.push(u, j / radialSegments);
    }
  }
  const stride = radialSegments + 1;
  for (let i = 1; i <= tubularSegments; i++) {
    for (let j = 1; j <= radialSegments; j++) {
      const a = stride * (i - 1) + (j - 1);
      const b = stride * i + (j - 1);
      const c = stride * i + j;
      const d = stride * (i - 1) + j;
      indices.push(a, b, d, b, c, d);
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(normals, 3));
  g.setAttribute("uv", new THREE.Float32BufferAttribute(uvs, 2));
  g.setIndex(indices);
  return g;
}

/** A Pixar-styled braided leather bullwhip swung from off-screen `from` so its tapered tip cracks on `to`. */
export class Whip {
  group = new THREE.Group();
  private lashMat = new THREE.MeshPhysicalMaterial({ color: "#7b451e", roughness: 0.42, metalness: 0.05, clearcoat: 0.25, clearcoatRoughness: 0.4 });
  private gripMat = new THREE.MeshPhysicalMaterial({ color: "#3d2210", roughness: 0.52, clearcoat: 0.15 });
  private brassMat = new THREE.MeshStandardMaterial({ color: "#e0b354", metalness: 0.85, roughness: 0.24 });
  private handleGroup = new THREE.Group();
  private handleGeos: THREE.BufferGeometry[] = [];
  private lash: THREE.Mesh | null = null;

  constructor() {
    const add = (g: THREE.BufferGeometry, m: THREE.Material, y: number, rx = 0) => {
      this.handleGeos.push(g);
      const mesh = new THREE.Mesh(g, m);
      mesh.position.y = y;
      mesh.rotation.x = rx;
      mesh.castShadow = true;
      this.handleGroup.add(mesh);
    };
    add(new THREE.CylinderGeometry(0.14, 0.17, 1.55, 14), this.gripMat, 0);
    // Wrapped leather grip ribs
    for (const y of [-0.45, -0.15, 0.15, 0.45]) {
      add(new THREE.TorusGeometry(0.165, 0.032, 8, 18), this.lashMat, y, Math.PI / 2);
    }
    // Brass ferrule collar + pommel strap loop
    add(new THREE.CylinderGeometry(0.155, 0.16, 0.18, 14), this.brassMat, 0.78);
    add(new THREE.TorusGeometry(0.24, 0.042, 8, 20), this.lashMat, -0.92, 0);
    this.group.add(this.handleGroup);
  }

  update(t: number, from: THREE.Vector3, to: THREE.Vector3, impacts: number[]) {
    const p = strike(t, impacts, 0.55, 0.4);
    const back = from.clone().add(new THREE.Vector3(-1.4, 3.6, -1.5));
    const tip = back.clone().lerp(to, p);
    const dir = tip.clone().sub(from);
    const len = dir.length();
    const side = new THREE.Vector3(0, 0, 1).cross(dir).normalize();
    const pts: THREE.Vector3[] = [];
    const N = 22;
    for (let i = 0; i < N; i++) {
      const u = i / (N - 1);
      // Dramatic comic S-whip curve: bold overhead arch near handle + snappy reverse curl toward tip
      const arch = Math.sin(u * Math.PI) * len * 0.24 * (1 - p * 0.35);
      const sCurve = Math.sin(u * Math.PI * 2.15) * len * 0.12 * (0.55 + 0.45 * p);
      const wave = Math.sin(u * 12 - t * 32) * 0.32 * u * (1 - p * 0.45);
      pts.push(from.clone().lerp(tip, u).addScaledVector(side, arch + sCurve + wave));
    }
    this.lash?.geometry.dispose();
    if (this.lash) this.group.remove(this.lash);
    const curve = new THREE.CatmullRomCurve3(pts);
    this.lash = new THREE.Mesh(taperedTube(curve, 64, 0.16, 0.032, 10), this.lashMat);
    this.lash.castShadow = true;
    this.group.add(this.lash);

    const startDir = pts[1].clone().sub(pts[0]).normalize();
    this.handleGroup.position.copy(from).addScaledVector(startDir, -0.78);
    this.handleGroup.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), startDir);
  }

  dispose() {
    this.lash?.geometry.dispose();
    this.handleGeos.forEach((g) => g.dispose());
    this.lashMat.dispose();
    this.gripMat.dispose();
    this.brassMat.dispose();
  }
}

/** A giant spring-loaded white cartoon glove (straight out of classic slapstick cartoons!) that BOINGS in to smack `to`. */
export class Hand {
  group = new THREE.Group();
  private glove = new THREE.Group();
  private springMesh: THREE.Mesh | null = null;
  private geos: THREE.BufferGeometry[] = [];
  private gloveMat = new THREE.MeshPhysicalMaterial({ color: "#f8f9fd", roughness: 0.26, metalness: 0.02, clearcoat: 0.32, clearcoatRoughness: 0.25 });
  private stitchMat = new THREE.MeshStandardMaterial({ color: "#3d4252", roughness: 0.5 });
  private springMat = new THREE.MeshStandardMaterial({ color: "#d5dce8", metalness: 0.88, roughness: 0.2 });

  constructor() {
    const add = (g: THREE.BufferGeometry, m: THREE.Material, x: number, y: number, z = 0, rz = 0, sx = 1, sy = 1, sz = 1) => {
      this.geos.push(g);
      const mesh = new THREE.Mesh(g, m);
      mesh.position.set(x, y, z);
      mesh.rotation.z = rz;
      mesh.scale.set(sx, sy, sz);
      mesh.castShadow = true;
      this.glove.add(mesh);
    };

    // Plump sculpted cartoon palm
    add(new THREE.SphereGeometry(0.56, 22, 18), this.gloveMat, 0, 0.02, 0, 0, 1.06, 0.98, 0.44);
    // Puffed cartoon glove cuff at wrist
    const cuffGeo = new THREE.TorusGeometry(0.36, 0.13, 12, 24);
    this.geos.push(cuffGeo);
    const cuff = new THREE.Mesh(cuffGeo, this.gloveMat);
    cuff.rotation.x = Math.PI / 2;
    cuff.position.set(0, -0.5, 0);
    cuff.scale.set(1.15, 0.65, 1);
    cuff.castShadow = true;
    this.glove.add(cuff);

    // 4 chunky splayed fingers + opposing thumb
    const fingers: [number, number, number, number][] = [
      [-0.36, 0.72, 0.16, 0.34],
      [-0.12, 0.84, 0.05, 0.44],
      [0.13, 0.82, -0.05, 0.43],
      [0.37, 0.68, -0.18, 0.32],
    ];
    for (const [x, y, rz, len] of fingers) {
      add(new THREE.CapsuleGeometry(0.125, len, 6, 12), this.gloveMat, x, y, 0, rz);
    }
    // Chunky cartoon thumb
    add(new THREE.CapsuleGeometry(0.135, 0.38, 6, 12), this.gloveMat, 0.62, 0.06, 0.04, -0.92);

    // Iconic 3 dark back-of-glove stitch lines (visible from both sides slightly proud)
    for (const [x, rz] of [
      [-0.18, 0.14],
      [0, 0],
      [0.18, -0.14],
    ]) {
      add(new THREE.CapsuleGeometry(0.025, 0.32, 4, 8), this.stitchMat, x, 0.05, -0.23, rz);
    }

    this.glove.scale.setScalar(1.45);
    this.group.add(this.glove);
  }

  /** `face`: direction the palm should face (towards the victim). */
  update(t: number, from: THREE.Vector3, to: THREE.Vector3, impacts: number[], face: THREE.Vector3) {
    const p = strike(t, impacts, 0.32, 0.36);
    const outDir = from.clone().sub(to).normalize();
    const anchor = from.clone().addScaledVector(outDir, 3.8);
    const handPos = from.clone().lerp(to, p);

    this.glove.position.copy(handPos);
    this.glove.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), face.clone().normalize());
    this.glove.rotateZ((1 - p) * 0.48);
    this.glove.updateMatrix();

    // Rebuild tight chunky coiled metallic spring connecting `anchor` → glove wrist!
    const wrist = new THREE.Vector3(0, -0.52, 0).applyMatrix4(this.glove.matrix);
    const axis = wrist.clone().sub(anchor);
    const len = Math.max(0.5, axis.length());
    const dir = axis.clone().normalize();
    const up = Math.abs(dir.y) > 0.9 ? new THREE.Vector3(1, 0, 0) : new THREE.Vector3(0, 1, 0);
    const uVec = new THREE.Vector3().crossVectors(dir, up).normalize();
    const vVec = new THREE.Vector3().crossVectors(dir, uVec).normalize();

    const coils = 12.5;
    const steps = 110;
    const radius = 0.56 + (1 - p) * 0.14;
    const sag = Math.sin(t * 22) * 0.12 * (1 - p);
    const pts: THREE.Vector3[] = [];
    for (let i = 0; i <= steps; i++) {
      const f = i / steps;
      const ang = f * coils * Math.PI * 2;
      const taper = Math.sin(Math.min(1, f * 8) * (Math.PI / 2)) * Math.sin(Math.min(1, (1 - f) * 8) * (Math.PI / 2));
      const r = radius * (0.28 + 0.72 * taper);
      const pt = anchor
        .clone()
        .addScaledVector(dir, f * len)
        .addScaledVector(uVec, Math.cos(ang) * r)
        .addScaledVector(vVec, Math.sin(ang) * r + Math.sin(f * Math.PI) * sag);
      pts.push(pt);
    }
    this.springMesh?.geometry.dispose();
    if (this.springMesh) this.group.remove(this.springMesh);
    this.springMesh = new THREE.Mesh(new THREE.TubeGeometry(new THREE.CatmullRomCurve3(pts), 110, 0.11, 8, false), this.springMat);
    this.springMesh.castShadow = true;
    this.group.add(this.springMesh);

    this.group.visible = t < impacts[impacts.length - 1] + 0.55;
  }

  dispose() {
    this.springMesh?.geometry.dispose();
    this.geos.forEach((g) => g.dispose());
    this.gloveMat.dispose();
    this.stitchMat.dispose();
    this.springMat.dispose();
  }
}

function makeStarGeo(points: number, outerR: number, innerR: number, depth = 0.12): THREE.ExtrudeGeometry {
  const shape = new THREE.Shape();
  for (let i = 0; i < points * 2; i++) {
    const r = i % 2 === 0 ? outerR : innerR;
    const a = (i / (points * 2)) * Math.PI * 2 - Math.PI / 2;
    const x = Math.cos(a) * r;
    const y = Math.sin(a) * r;
    if (i === 0) shape.moveTo(x, y);
    else shape.lineTo(x, y);
  }
  shape.closePath();
  const g = new THREE.ExtrudeGeometry(shape, { depth, bevelEnabled: true, bevelThickness: 0.04, bevelSize: 0.035, bevelSegments: 2 });
  g.center();
  return g;
}

interface Spark {
  mesh: THREE.Mesh;
  origin: THREE.Vector3;
  vel: THREE.Vector3;
  spin: THREE.Vector3;
  born: number;
  life: number;
  baseScale: number;
}

/** 3D comic starburst sparks, action streaks, and shockwave ring erupting on every hit! */
export class ImpactFX {
  group = new THREE.Group();
  private star5Geo = makeStarGeo(5, 0.48, 0.21, 0.12);
  private star4Geo = makeStarGeo(4, 0.44, 0.13, 0.1);
  private streakGeo = new THREE.CapsuleGeometry(0.045, 0.7, 4, 6);
  private ringGeo = new THREE.TorusGeometry(1.0, 0.095, 10, 36);
  private starMat = new THREE.MeshStandardMaterial({ color: "#ffe44d", emissive: "#ff9900", emissiveIntensity: 0.95, roughness: 0.22, metalness: 0.2 });
  private streakMat = new THREE.MeshBasicMaterial({ color: "#fff3a6", transparent: true, opacity: 0.95 });
  private ringMat = new THREE.MeshBasicMaterial({ color: "#ffd60a", transparent: true, opacity: 0, blending: THREE.AdditiveBlending, depthWrite: false });
  private sparks: Spark[] = [];
  private ring: THREE.Mesh;
  private ringBorn = -10;

  constructor() {
    this.ring = new THREE.Mesh(this.ringGeo, this.ringMat);
    this.ring.visible = false;
    this.group.add(this.ring);
  }

  trigger(pos: THREE.Vector3, nowSec: number) {
    this.ring.position.copy(pos);
    this.ringBorn = nowSec;
    this.ring.visible = true;

    for (let i = 0; i < 11; i++) {
      const isStar = i < 7;
      const geo = isStar ? (i % 2 === 0 ? this.star5Geo : this.star4Geo) : this.streakGeo;
      const mesh = new THREE.Mesh(geo, isStar ? this.starMat : this.streakMat);
      const ang = (i / 11) * Math.PI * 2 + (Math.random() - 0.5) * 0.45;
      const speed = isStar ? 3.8 + Math.random() * 3.8 : 6.0 + Math.random() * 3.5;
      const vel = new THREE.Vector3(Math.cos(ang) * speed, Math.sin(ang) * speed + 1.8, (Math.random() - 0.3) * 3.2);
      if (!isStar) mesh.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), vel.clone().normalize());
      mesh.position.copy(pos);
      this.group.add(mesh);
      this.sparks.push({
        mesh,
        origin: pos.clone(),
        vel,
        spin: new THREE.Vector3((Math.random() - 0.5) * 10, (Math.random() - 0.5) * 10, (Math.random() - 0.5) * 12),
        born: nowSec,
        life: isStar ? 0.72 + Math.random() * 0.25 : 0.36 + Math.random() * 0.14,
        baseScale: isStar ? 0.65 + Math.random() * 0.65 : 0.9,
      });
    }
  }

  update(nowSec: number) {
    const rAge = nowSec - this.ringBorn;
    if (rAge >= 0 && rAge < 0.42) {
      const k = rAge / 0.42;
      this.ring.visible = true;
      this.ring.scale.setScalar(0.35 + ease(k) * 2.6);
      this.ringMat.opacity = (1 - k) * 0.85;
    } else {
      this.ring.visible = false;
    }

    for (let i = this.sparks.length - 1; i >= 0; i--) {
      const sp = this.sparks[i];
      const age = nowSec - sp.born;
      if (age >= sp.life) {
        this.group.remove(sp.mesh);
        this.sparks.splice(i, 1);
        continue;
      }
      const k = age / sp.life;
      sp.mesh.position.set(
        sp.origin.x + sp.vel.x * age,
        sp.origin.y + sp.vel.y * age - 4.8 * age * age,
        sp.origin.z + sp.vel.z * age,
      );
      if (sp.mesh.geometry !== this.streakGeo) {
        sp.mesh.rotation.set(sp.spin.x * age, sp.spin.y * age, sp.spin.z * age);
      }
      const pop = k < 0.18 ? k / 0.18 : 1 - (k - 0.18) / 0.82;
      sp.mesh.scale.setScalar(Math.max(0.01, sp.baseScale * pop));
    }
  }

  dispose() {
    this.sparks.forEach((sp) => this.group.remove(sp.mesh));
    this.sparks = [];
    this.star5Geo.dispose();
    this.star4Geo.dispose();
    this.streakGeo.dispose();
    this.ringGeo.dispose();
    this.starMat.dispose();
    this.streakMat.dispose();
    this.ringMat.dispose();
  }
}
