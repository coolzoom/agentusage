import * as THREE from "three";
import { RoomEnvironment } from "three/examples/jsm/environments/RoomEnvironment.js";

/** Configure ACES filmic tone mapping and crisp PBR output on a WebGLRenderer. */
export function setupStudioRenderer(renderer: THREE.WebGLRenderer, opts?: { shadows?: boolean }) {
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  renderer.setClearColor(0, 0);
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.12;
  if (opts?.shadows) {
    renderer.shadowMap.enabled = true;
    renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  }
}

/** Synthesizes a soft studio reflection map via PMREM + RoomEnvironment (zero external HDR assets). */
export function attachStudioEnv(renderer: THREE.WebGLRenderer, scene: THREE.Scene, intensity = 0.72): () => void {
  const pmrem = new THREE.PMREMGenerator(renderer);
  const env = new RoomEnvironment();
  const rt = pmrem.fromScene(env, 0.04);
  scene.environment = rt.texture;
  scene.environmentIntensity = intensity;
  return () => {
    if (scene.environment === rt.texture) scene.environment = null;
    rt.dispose();
    env.dispose();
    pmrem.dispose();
  };
}

/** Procedural weathered oak plank texture for the floating theater stage. */
function makePlankTextures() {
  const W = 1024;
  const H = 512;
  const colorCv = document.createElement("canvas");
  colorCv.width = W;
  colorCv.height = H;
  const ctx = colorCv.getContext("2d")!;

  const bumpCv = document.createElement("canvas");
  bumpCv.width = W;
  bumpCv.height = H;
  const bctx = bumpCv.getContext("2d")!;

  const planks = 7;
  const ph = H / planks;
  let seed = 42;
  const rand = () => {
    seed = (seed * 1664525 + 1013904223) >>> 0;
    return seed / 4294967296;
  };

  for (let i = 0; i < planks; i++) {
    const y0 = i * ph;
    const tone = (rand() - 0.5) * 18;
    const r = Math.round(136 + tone);
    const g = Math.round(92 + tone * 0.75);
    const b = Math.round(58 + tone * 0.5);
    ctx.fillStyle = `rgb(${r},${g},${b})`;
    ctx.fillRect(0, y0, W, ph);

    bctx.fillStyle = "#888";
    bctx.fillRect(0, y0, W, ph);

    // Wood grain streaks
    for (let s = 0; s < 38; s++) {
      const sy = y0 + rand() * ph;
      const dark = rand() > 0.45;
      ctx.strokeStyle = dark ? `rgba(52, 30, 14, ${0.08 + rand() * 0.14})` : `rgba(196, 148, 102, ${0.06 + rand() * 0.1})`;
      ctx.lineWidth = 1 + rand() * 2.5;
      ctx.beginPath();
      ctx.moveTo(0, sy);
      const wave = (rand() - 0.5) * 8;
      ctx.bezierCurveTo(W * 0.33, sy + wave, W * 0.66, sy - wave, W, sy + (rand() - 0.5) * 4);
      ctx.stroke();

      bctx.strokeStyle = dark ? "rgba(40,40,40,0.22)" : "rgba(210,210,210,0.16)";
      bctx.lineWidth = 1.5;
      bctx.beginPath();
      bctx.moveTo(0, sy);
      bctx.lineTo(W, sy);
      bctx.stroke();
    }

    // Occasional vertical plank butt joints + nails
    const joint = (0.18 + ((i * 0.37) % 0.66)) * W;
    ctx.fillStyle = "rgba(30, 16, 8, 0.55)";
    ctx.fillRect(joint, y0, 3, ph);
    bctx.fillStyle = "#181818";
    bctx.fillRect(joint, y0, 4, ph);

    for (const nx of [joint - 12, joint + 14]) {
      for (const ny of [y0 + ph * 0.28, y0 + ph * 0.72]) {
        ctx.fillStyle = "rgba(38, 24, 14, 0.55)";
        ctx.beginPath();
        ctx.arc(nx, ny, 3.2, 0, Math.PI * 2);
        ctx.fill();
      }
    }

    // Plank seam
    ctx.fillStyle = "rgba(28, 14, 6, 0.75)";
    ctx.fillRect(0, y0, W, 3);
    ctx.fillStyle = "rgba(220, 175, 130, 0.14)";
    ctx.fillRect(0, y0 + 3, W, 2);

    bctx.fillStyle = "#101010";
    bctx.fillRect(0, y0, W, 4);
  }

  // Soft stage edge vignette
  const vig = ctx.createRadialGradient(W * 0.5, H * 0.52, H * 0.12, W * 0.5, H * 0.5, W * 0.6);
  vig.addColorStop(0, "rgba(255, 224, 168, 0.16)");
  vig.addColorStop(0.65, "rgba(0, 0, 0, 0)");
  vig.addColorStop(1, "rgba(12, 8, 6, 0.52)");
  ctx.fillStyle = vig;
  ctx.fillRect(0, 0, W, H);

  const map = new THREE.CanvasTexture(colorCv);
  map.colorSpace = THREE.SRGBColorSpace;
  map.anisotropy = 4;
  const bumpMap = new THREE.CanvasTexture(bumpCv);
  bumpMap.anisotropy = 4;
  return { map, bumpMap };
}

function makeRadialTexture(stops: [number, string][], size = 256): THREE.CanvasTexture {
  const cv = document.createElement("canvas");
  cv.width = cv.height = size;
  const ctx = cv.getContext("2d")!;
  const g = ctx.createRadialGradient(size / 2, size / 2, 0, size / 2, size / 2, size / 2);
  for (const [o, c] of stops) g.addColorStop(o, c);
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, size, size);
  const t = new THREE.CanvasTexture(cv);
  t.colorSpace = THREE.SRGBColorSpace;
  return t;
}

export interface TheaterProps {
  group: THREE.Group;
  update(t: number): void;
  dispose(): void;
}

/** Floating wooden theater stage deck + soft volumetric golden spotlight cone + drifting dust motes. */
export function createTheaterStage(deckY: number, width = 18.5, depth = 7.8): TheaterProps {
  const group = new THREE.Group();
  const geos: THREE.BufferGeometry[] = [];
  const mats: THREE.Material[] = [];
  const texs: THREE.Texture[] = [];

  const { map, bumpMap } = makePlankTextures();
  texs.push(map, bumpMap);

  const deckH = 0.52;
  const deckGeo = new THREE.BoxGeometry(width, deckH, depth);
  const sideMat = new THREE.MeshStandardMaterial({ color: "#4e321d", roughness: 0.78, metalness: 0.05, bumpMap, bumpScale: 0.06 });
  const topMat = new THREE.MeshStandardMaterial({ map, bumpMap, bumpScale: 0.08, roughness: 0.66, metalness: 0.04 });
  const bottomMat = new THREE.MeshStandardMaterial({ color: "#24160d", roughness: 0.9 });
  geos.push(deckGeo);
  mats.push(sideMat, topMat, bottomMat);

  const deck = new THREE.Mesh(deckGeo, [sideMat, sideMat, topMat, bottomMat, sideMat, sideMat]);
  deck.position.set(0, deckY - deckH / 2, 0.25);
  deck.receiveShadow = true;
  group.add(deck);

  // Chunky wooden trim apron along the front edge for handcrafted theater-plank silhouette
  const trimGeo = new THREE.BoxGeometry(width + 0.16, 0.22, 0.24);
  const trimMat = new THREE.MeshStandardMaterial({ color: "#68442a", roughness: 0.62, metalness: 0.06, bumpMap, bumpScale: 0.05 });
  geos.push(trimGeo);
  mats.push(trimMat);
  const trim = new THREE.Mesh(trimGeo, trimMat);
  trim.position.set(0, deckY - 0.13, 0.25 + depth / 2 + 0.05);
  trim.receiveShadow = true;
  group.add(trim);

  // Subtle dark contact shadow underneath so the stage feels like it hovers above the macOS desktop
  const shadowTex = makeRadialTexture([
    [0, "rgba(0, 0, 0, 0.58)"],
    [0.55, "rgba(0, 0, 0, 0.34)"],
    [1, "rgba(0, 0, 0, 0)"],
  ]);
  texs.push(shadowTex);
  const shadowGeo = new THREE.PlaneGeometry(width * 1.18, depth * 1.45);
  const shadowMat = new THREE.MeshBasicMaterial({ map: shadowTex, transparent: true, depthWrite: false });
  geos.push(shadowGeo);
  mats.push(shadowMat);
  const shadow = new THREE.Mesh(shadowGeo, shadowMat);
  shadow.rotation.x = -Math.PI / 2;
  shadow.position.set(0, deckY - deckH - 0.35, 0.25);
  group.add(shadow);

  // Warm golden spotlight pool on the floorboards under the center victim (rich warm amber, non-clipping)
  const poolTex = makeRadialTexture([
    [0, "rgba(255, 226, 158, 0.38)"],
    [0.45, "rgba(255, 198, 118, 0.17)"],
    [0.82, "rgba(255, 180, 90, 0.04)"],
    [1, "rgba(255, 180, 90, 0)"],
  ]);
  texs.push(poolTex);
  const poolGeo = new THREE.CircleGeometry(4.1, 48);
  const poolMat = new THREE.MeshBasicMaterial({ map: poolTex, transparent: true, blending: THREE.AdditiveBlending, depthWrite: false });
  geos.push(poolGeo);
  mats.push(poolMat);
  const pool = new THREE.Mesh(poolGeo, poolMat);
  pool.rotation.x = -Math.PI / 2;
  pool.position.set(0, deckY + 0.012, 1.35);
  group.add(pool);

  // Volumetric golden spotlight cone with soft Fresnel edges + vertical gradient
  const coneH = 15.5;
  const coneGeo = new THREE.CylinderGeometry(0.7, 4.35, coneH, 48, 1, true);
  const coneMat = new THREE.ShaderMaterial({
    transparent: true,
    depthWrite: false,
    side: THREE.DoubleSide,
    blending: THREE.AdditiveBlending,
    uniforms: {
      uColor: { value: new THREE.Color("#ffd685") },
      uOpacity: { value: 0.23 },
    },
    vertexShader: `
      varying vec2 vUv;
      varying vec3 vNormalView;
      varying vec3 vViewPos;
      void main() {
        vUv = uv;
        vec4 mv = modelViewMatrix * vec4(position, 1.0);
        vViewPos = -mv.xyz;
        vNormalView = normalize(normalMatrix * normal);
        gl_Position = projectionMatrix * mv;
      }
    `,
    fragmentShader: `
      uniform vec3 uColor;
      uniform float uOpacity;
      varying vec2 vUv;
      varying vec3 vNormalView;
      varying vec3 vViewPos;
      void main() {
        vec3 vDir = normalize(vViewPos);
        float edge = pow(abs(dot(normalize(vNormalView), vDir)), 1.55);
        float topFade = smoothstep(1.0, 0.72, vUv.y);
        float bottomFade = smoothstep(0.0, 0.35, vUv.y);
        float intensity = edge * bottomFade * (0.35 + 0.65 * vUv.y) * (0.4 + 0.6 * topFade);
        gl_FragColor = vec4(uColor, intensity * uOpacity);
      }
    `,
  });
  geos.push(coneGeo);
  mats.push(coneMat);
  const cone = new THREE.Mesh(coneGeo, coneMat);
  cone.position.set(0, deckY + coneH / 2 - 0.15, 1.35);
  group.add(cone);

  // Subtle floating golden dust motes drifting inside the spotlight beam
  const MOTE_COUNT = 32;
  const positions = new Float32Array(MOTE_COUNT * 3);
  const basePos = new Float32Array(MOTE_COUNT * 3);
  const phases = new Float32Array(MOTE_COUNT);
  for (let i = 0; i < MOTE_COUNT; i++) {
    const h = Math.random() * 10.5;
    const maxR = 0.8 + (1 - h / 11) * 3.2;
    const ang = Math.random() * Math.PI * 2;
    const rad = Math.sqrt(Math.random()) * maxR;
    const x = Math.cos(ang) * rad;
    const y = deckY + 0.5 + h;
    const z = 1.35 + Math.sin(ang) * rad;
    basePos[i * 3] = positions[i * 3] = x;
    basePos[i * 3 + 1] = positions[i * 3 + 1] = y;
    basePos[i * 3 + 2] = positions[i * 3 + 2] = z;
    phases[i] = Math.random() * Math.PI * 2;
  }
  const moteTex = makeRadialTexture(
    [
      [0, "rgba(255, 245, 210, 1)"],
      [0.4, "rgba(255, 224, 150, 0.55)"],
      [1, "rgba(255, 210, 120, 0)"],
    ],
    64,
  );
  texs.push(moteTex);
  const moteGeo = new THREE.BufferGeometry();
  moteGeo.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  const moteMat = new THREE.PointsMaterial({
    map: moteTex,
    size: 0.22,
    transparent: true,
    opacity: 0.72,
    blending: THREE.AdditiveBlending,
    depthWrite: false,
  });
  geos.push(moteGeo);
  mats.push(moteMat);
  const motes = new THREE.Points(moteGeo, moteMat);
  group.add(motes);

  return {
    group,
    update(t: number) {
      coneMat.uniforms.uOpacity.value = 0.21 + 0.025 * Math.sin(t * 2.1);
      const attr = moteGeo.attributes.position as THREE.BufferAttribute;
      for (let i = 0; i < MOTE_COUNT; i++) {
        const p = phases[i];
        attr.setXYZ(
          i,
          basePos[i * 3] + Math.sin(t * 0.6 + p) * 0.28,
          basePos[i * 3 + 1] + ((t * 0.35 + p) % 2.4) - 1.2,
          basePos[i * 3 + 2] + Math.cos(t * 0.5 + p) * 0.25,
        );
      }
      attr.needsUpdate = true;
    },
    dispose() {
      geos.forEach((g) => g.dispose());
      mats.forEach((m) => m.dispose());
      texs.forEach((tx) => tx.dispose());
    },
  };
}
