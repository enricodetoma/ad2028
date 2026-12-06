/**
 * Three.js orbital view (Stage 2 step 2.14). Loaded with a dynamic `import()` only when the player
 * opens it, so the surface view never pays for Three.js. It is a schematic (not to scale) of the
 * Sun–Earth system: Earth, the Moon, the lunar orbit and L1–L5 with the satellites on station.
 * Labels and the accessible slot list are DOM; the canvas is decorative.
 */
import {
  AmbientLight,
  BufferGeometry,
  Color,
  ConeGeometry,
  DirectionalLight,
  DoubleSide,
  Group,
  Line,
  LineBasicMaterial,
  Mesh,
  MeshBasicMaterial,
  MeshStandardMaterial,
  OctahedronGeometry,
  PerspectiveCamera,
  QuadraticBezierCurve3,
  RingGeometry,
  SRGBColorSpace,
  Scene,
  SphereGeometry,
  TextureLoader,
  Vector3,
  WebGLRenderer,
} from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import marsGlobeUrl from './assets/mars-globe.webp?no-inline';
import titanGlobeUrl from './assets/titan-globe.webp?no-inline';
import { ownerColor } from './canvas-renderer';
import type { NodeKey, PlayerViewMsg, SurfaceLayerKey } from './protocol';

export interface OrbitView {
  /** Updates the scene for a new turn. */
  update(view: PlayerViewMsg): void;
  /** Screen positions (CSS pixels inside the container) of each node, for DOM labels. */
  dispose(): void;
}

/** Schematic positions (units are arbitrary). The Sun lies towards -x. */
export const NODE_POSITIONS: Record<NodeKey, [number, number, number]> = {
  lunar_orbit: [0.55, 0, 3.4],
  l1: [-3, 0, 0],
  l2: [3, 0, 0],
  l3: [0, 0, -7],
  l4: [-3.5, 0, -6.06],
  l5: [-3.5, 0, 6.06],
  mars_orbit: [7.52, 0.3, -3.2],
  titan_orbit: [-2.4, 0.55, 9.6],
  ceres_orbit: [9.4, 0.2, 3.8],
  jovian_flyby: [5.4, 0.45, 7.9],
  enceladus_refuel: [-3.6, 0.18, 8.15],
  charon_l1: [1.1, 0.35, 11.6],
};

export function webglAvailable(): boolean {
  try {
    const canvas = document.createElement('canvas');
    return !!(canvas.getContext('webgl2') ?? canvas.getContext('webgl'));
  } catch {
    return false;
  }
}

export function createOrbitView(
  container: HTMLElement,
  initial: PlayerViewMsg,
  label: (node: NodeKey) => string,
): OrbitView {
  const renderer = new WebGLRenderer({ antialias: true, alpha: true });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  container.appendChild(renderer.domElement);
  renderer.domElement.setAttribute('aria-hidden', 'true');

  const scene = new Scene();
  const camera = new PerspectiveCamera(45, 1, 0.1, 100);
  camera.position.set(0, 9, 12);
  const controls = new OrbitControls(camera, renderer.domElement);
  controls.enableDamping = true;
  controls.maxDistance = 30;
  controls.minDistance = 4;

  scene.add(new AmbientLight(0x8899bb, 0.7));
  const sun = new DirectionalLight(0xfff4d6, 2.2);
  sun.position.set(-10, 2, 0);
  scene.add(sun);

  const earth = new Mesh(
    new SphereGeometry(0.9, 32, 24),
    new MeshStandardMaterial({ color: 0x2f6fb5, roughness: 0.8 }),
  );
  scene.add(earth);
  const marsBody = new Mesh(
    new SphereGeometry(0.48, 24, 16),
    new MeshStandardMaterial({ color: 0xc2623c, roughness: 0.9 }),
  );
  marsBody.position.set(6.8, 0.3, -3.2);
  marsBody.rotation.z = 0.44;
  let disposed = false;
  const marsTexture = new TextureLoader().load(marsGlobeUrl, (texture) => {
    if (disposed) return;
    texture.colorSpace = SRGBColorSpace;
    marsBody.material.map = texture;
    marsBody.material.color.set(0xffffff);
    marsBody.material.needsUpdate = true;
  });
  scene.add(marsBody);
  const marsRing = Array.from({ length: 49 }, (_, i) => {
    const angle = (i / 48) * Math.PI * 2;
    return new Vector3(Math.cos(angle) * 0.72, 0, Math.sin(angle) * 0.72).add(marsBody.position);
  });
  const marsOrbit = new Line(
    new BufferGeometry().setFromPoints(marsRing),
    new LineBasicMaterial({ color: 0x986048 }),
  );
  scene.add(marsOrbit);
  const marsRoute = new QuadraticBezierCurve3(
    new Vector3(...NODE_POSITIONS.lunar_orbit),
    new Vector3(6.1, 0.7, 3.8),
    new Vector3(...NODE_POSITIONS.mars_orbit),
  );
  const transfer = new Line(
    new BufferGeometry().setFromPoints(marsRoute.getPoints(30)),
    new LineBasicMaterial({ color: 0x6e3a28 }),
  );
  scene.add(transfer);

  // Outer schematic: ringed Saturn, hazy Titan globe, TitanOrbit node and Mars -> Titan route.
  const saturnBody = new Mesh(
    new SphereGeometry(0.86, 28, 20),
    new MeshStandardMaterial({ color: 0xd9b36c, roughness: 0.78 }),
  );
  saturnBody.position.set(-4.8, 0.65, 9.6);
  scene.add(saturnBody);
  const saturnRings = new Mesh(
    new RingGeometry(1.12, 2.05, 48),
    new MeshStandardMaterial({
      color: 0xc9ab72,
      side: DoubleSide,
      transparent: true,
      opacity: 0.72,
      roughness: 0.9,
    }),
  );
  saturnRings.position.copy(saturnBody.position);
  saturnRings.rotation.x = Math.PI / 2 - 0.36;
  saturnRings.rotation.y = 0.22;
  scene.add(saturnRings);
  const titanBody = new Mesh(
    new SphereGeometry(0.42, 24, 16),
    new MeshStandardMaterial({ color: 0xd48d46, roughness: 0.88 }),
  );
  titanBody.position.set(-2.95, 0.55, 9.6);
  const titanTexture = new TextureLoader().load(titanGlobeUrl, (texture) => {
    if (disposed) return;
    texture.colorSpace = SRGBColorSpace;
    titanBody.material.map = texture;
    titanBody.material.color.set(0xffffff);
    titanBody.material.needsUpdate = true;
  });
  scene.add(titanBody);
  const titanRingPts = Array.from({ length: 49 }, (_, i) => {
    const angle = (i / 48) * Math.PI * 2;
    return new Vector3(Math.cos(angle) * 0.55, 0, Math.sin(angle) * 0.55).add(titanBody.position);
  });
  const titanOrbit = new Line(
    new BufferGeometry().setFromPoints(titanRingPts),
    new LineBasicMaterial({ color: 0xbf8441 }),
  );
  scene.add(titanOrbit);
  const titanRoute = new QuadraticBezierCurve3(
    new Vector3(...NODE_POSITIONS.mars_orbit),
    new Vector3(4.8, 1.1, 6.2),
    new Vector3(...NODE_POSITIONS.titan_orbit),
  );
  const titanTransfer = new Line(
    new BufferGeometry().setFromPoints(titanRoute.getPoints(32)),
    new LineBasicMaterial({ color: 0x8f5b28 }),
  );
  scene.add(titanTransfer);
  // Procedural Ceres dwarf planet & Main Belt schematic (no raster texture assets).
  const ceresBody = new Mesh(
    new SphereGeometry(0.32, 22, 14),
    new MeshStandardMaterial({ color: 0x6b707a, roughness: 0.94 }),
  );
  ceresBody.position.set(8.85, 0.2, 3.8);
  scene.add(ceresBody);
  const ceresBeltPts = Array.from({ length: 65 }, (_, i) => {
    const a = (i / 64) * Math.PI * 2;
    return new Vector3(Math.cos(a) * 9.6, 0.15, Math.sin(a) * 9.6);
  });
  const ceresBeltRing = new Line(
    new BufferGeometry().setFromPoints(ceresBeltPts),
    new LineBasicMaterial({ color: 0x454c59 }),
  );
  scene.add(ceresBeltRing);
  const ceresRingPts = Array.from({ length: 49 }, (_, i) => {
    const a = (i / 48) * Math.PI * 2;
    return new Vector3(Math.cos(a) * 0.55, 0, Math.sin(a) * 0.55).add(ceresBody.position);
  });
  const ceresOrbit = new Line(
    new BufferGeometry().setFromPoints(ceresRingPts),
    new LineBasicMaterial({ color: 0x7e8a9c }),
  );
  scene.add(ceresOrbit);
  const ceresRoute = new QuadraticBezierCurve3(
    new Vector3(...NODE_POSITIONS.mars_orbit),
    new Vector3(8.9, 0.65, 0.2),
    new Vector3(...NODE_POSITIONS.ceres_orbit),
  );
  const ceresTransfer = new Line(
    new BufferGeometry().setFromPoints(ceresRoute.getPoints(24)),
    new LineBasicMaterial({ color: 0x5c6878 }),
  );
  scene.add(ceresTransfer);
  // Procedural Jupiter & Europa flyby ellipse (asset-free).
  const jupiterBody = new Mesh(
    new SphereGeometry(0.82, 24, 16),
    new MeshStandardMaterial({ color: 0xc9966b, roughness: 0.78 }),
  );
  jupiterBody.position.set(4.65, 0.45, 7.6);
  scene.add(jupiterBody);
  const europaBody = new Mesh(
    new SphereGeometry(0.24, 18, 12),
    new MeshStandardMaterial({ color: 0xc8deee, roughness: 0.72 }),
  );
  europaBody.position.set(...NODE_POSITIONS.jovian_flyby);
  scene.add(europaBody);
  const jovianFlybyPts = Array.from({ length: 49 }, (_, i) => {
    const a = (i / 48) * Math.PI * 2;
    return new Vector3(Math.cos(a) * 1.15, 0, Math.sin(a) * 0.72).add(jupiterBody.position);
  });
  const jovianFlybyOrbit = new Line(
    new BufferGeometry().setFromPoints(jovianFlybyPts),
    new LineBasicMaterial({ color: 0x6ba7cf }),
  );
  scene.add(jovianFlybyOrbit);
  const europaRoute = new QuadraticBezierCurve3(
    new Vector3(...NODE_POSITIONS.ceres_orbit),
    new Vector3(7.6, 0.75, 6.2),
    new Vector3(...NODE_POSITIONS.jovian_flyby),
  );
  const europaTransfer = new Line(
    new BufferGeometry().setFromPoints(europaRoute.getPoints(24)),
    new LineBasicMaterial({ color: 0x5689ad }),
  );
  scene.add(europaTransfer);
  const moonPivot = new Group();
  const moon = new Mesh(
    new SphereGeometry(0.28, 24, 16),
    new MeshStandardMaterial({ color: 0xbbb8b0, roughness: 1 }),
  );
  moon.position.set(0, 0, 3.4);
  moonPivot.add(moon);
  scene.add(moonPivot);

  // Moon orbit ring and the Sun–Earth axis.
  const ring = new BufferGeometry().setFromPoints(
    Array.from({ length: 65 }, (_, i) => {
      const a = (i / 64) * Math.PI * 2;
      return new Vector3(Math.sin(a) * 3.4, 0, Math.cos(a) * 3.4);
    }),
  );
  scene.add(new Line(ring, new LineBasicMaterial({ color: 0x445066 })));
  scene.add(
    new Line(
      new BufferGeometry().setFromPoints([new Vector3(-8, 0, 0), new Vector3(8, 0, 0)]),
      new LineBasicMaterial({ color: 0x2b3345 }),
    ),
  );

  const outerScene = new Group();
  scene.add(outerScene);
  const enceladus = new Group();
  const plutoSystem = new Group();
  outerScene.add(enceladus, plutoSystem);
  const body = (group: Group, radius: number, position: Vector3, color: number) => {
    const mesh = new Mesh(
      new SphereGeometry(radius, 24, 16),
      new MeshStandardMaterial({ color, roughness: 0.92 }),
    );
    mesh.position.copy(position);
    group.add(mesh);
    return mesh;
  };
  const enceladusMoon = body(enceladus, 0.22, new Vector3(-3.9, 0.18, 8.12), 0xdef4ff);
  for (const x of [-0.12, -0.035, 0.065, 0.13]) {
    const jet = new Mesh(
      new ConeGeometry(0.06, 0.34, 9, 1, true),
      new MeshBasicMaterial({
        color: 0xb9e8ff,
        transparent: true,
        opacity: 0.58,
        side: DoubleSide,
      }),
    );
    jet.rotation.z = Math.PI + x * 2;
    jet.position.copy(enceladusMoon.position).add(new Vector3(x, -0.29, 0));
    enceladus.add(jet);
  }
  const pluto = body(plutoSystem, 0.41, new Vector3(1.7, 0.28, 11.55), 0xc8927d);
  body(plutoSystem, 0.2, new Vector3(0.6, 0.39, 11.67), 0x9c9da7);
  const departure = new QuadraticBezierCurve3(
    pluto.position.clone(),
    new Vector3(4.2, 1.15, 11.6),
    new Vector3(6.4, 1.2, 14.2),
  );
  plutoSystem.add(
    new Line(
      new BufferGeometry().setFromPoints(departure.getPoints(24)),
      new LineBasicMaterial({ color: 0xbcd8ff }),
    ),
  );

  const outerVisible = new Map<NodeKey, boolean>();
  const showNode = (node: NodeKey) => outerVisible.get(node) ?? true;

  // Node markers.
  const nodeGroup = new Group();
  const nodeMarkers = new Map<string, Mesh>();
  for (const [key, p] of Object.entries(NODE_POSITIONS)) {
    const marker = new Mesh(
      new SphereGeometry(0.1, 12, 8),
      new MeshBasicMaterial({ color: key === 'l1' ? 0xffe066 : 0x9aa3ba }),
    );
    marker.position.set(...p);
    nodeGroup.add(marker);
    nodeMarkers.set(key, marker);
  }
  scene.add(nodeGroup);

  // Shade cone from L1 towards Earth: wider when the anomaly is high (a hint, the numbers are in the HUD).
  const cone = new Mesh(
    new ConeGeometry(0.5, 2.1, 24, 1, true),
    new MeshBasicMaterial({ color: 0xffe066, transparent: true, opacity: 0.18, wireframe: true }),
  );
  cone.rotation.z = Math.PI / 2;
  cone.position.set(-1.9, 0, 0);
  scene.add(cone);

  const satellites = new Group();
  scene.add(satellites);
  const asiArcs = new Group();
  scene.add(asiArcs);

  function nodeForSurface(layer: SurfaceLayerKey): NodeKey {
    switch (layer) {
      case 'mars':
        return 'mars_orbit';
      case 'titan':
        return 'titan_orbit';
      case 'ceres':
        return 'ceres_orbit';
      case 'europa':
        return 'jovian_flyby';
      case 'pluto':
        return 'charon_l1';
      default:
        return 'lunar_orbit';
    }
  }

  function update(view: PlayerViewMsg): void {
    const earthMat = earth.material;
    if (earthMat instanceof MeshStandardMaterial) {
      earthMat.color.setHex(view.asi?.earth_lost ? 0x6b1420 : 0x2f6fb5);
    }
    const showEnceladus = ['europa_scenario', 'pluto_scenario', 'solar_odyssey'].includes(
      view.victory_mode,
    );
    const showPluto = Boolean(view.outer_surfaces?.pluto);
    outerVisible.set('enceladus_refuel', showEnceladus);
    outerVisible.set('charon_l1', showPluto);
    enceladus.visible = showEnceladus;
    plutoSystem.visible = showPluto;
    for (const [node, marker] of nodeMarkers) marker.visible = showNode(node as NodeKey);
    for (const child of satellites.children) {
      if (child instanceof Mesh) {
        child.geometry.dispose();
        child.material.dispose();
      }
    }
    satellites.clear();
    for (const child of asiArcs.children) {
      if (child instanceof Line) {
        child.geometry.dispose();
        child.material.dispose();
      }
    }
    asiArcs.clear();
    const perNode = new Map<string, number>();
    for (const s of view.satellites) {
      const i = perNode.get(s.node) ?? 0;
      perNode.set(s.node, i + 1);
      const base = NODE_POSITIONS[s.node];
      const angle = i * 0.9;
      const radius = 0.22 + Math.floor(i / 7) * 0.12;
      const mesh = new Mesh(
        s.kind === 'enceladus_refuel_depot'
          ? new SphereGeometry(0.15, 8, 6)
          : s.kind === 'plume_skimmer' || s.kind === 'plume_spectrometer'
            ? new ConeGeometry(0.07, 0.21, 5)
            : s.kind === 'sgl_precursor' || s.kind === 'charon_optical_relay'
              ? new RingGeometry(0.04, 0.12, 12)
              : new OctahedronGeometry(
                  s.kind === 'shipyard_module' ? 0.11 : s.kind === 'interceptor_sat' ? 0.1 : 0.08,
                ),
        new MeshBasicMaterial({
          color: new Color(ownerColor(s.owner)),
          wireframe: s.arrival_turn > view.turn,
        }),
      );
      mesh.position.set(
        base[0] + Math.cos(angle) * radius,
        base[1] + 0.05 * (i % 3),
        base[2] + Math.sin(angle) * radius,
      );
      satellites.add(mesh);
    }
    if (view.asi) {
      for (const p of view.asi.probes) {
        const fromPos: readonly [number, number, number] = p.from
          ? NODE_POSITIONS[nodeForSurface(p.from)]
          : [0, 0, 0];
        const toPos = NODE_POSITIONS[nodeForSurface(p.target_layer)];
        const mid = new Vector3(
          (fromPos[0] + toPos[0]) * 0.5,
          Math.max(fromPos[1], toPos[1]) + 0.85,
          (fromPos[2] + toPos[2]) * 0.5,
        );
        const line = new Line(
          new BufferGeometry().setFromPoints([
            new Vector3(fromPos[0], fromPos[1], fromPos[2]),
            mid,
            new Vector3(toPos[0], toPos[1], toPos[2]),
          ]),
          new LineBasicMaterial({ color: 0xe6194b }),
        );
        asiArcs.add(line);
      }
      for (const st of view.asi.strikes) {
        const fromPos = NODE_POSITIONS[nodeForSurface(st.from)];
        const toPos = NODE_POSITIONS[nodeForSurface(st.target_layer)];
        const mid = new Vector3(
          (fromPos[0] + toPos[0]) * 0.5,
          Math.max(fromPos[1], toPos[1]) + 0.65,
          (fromPos[2] + toPos[2]) * 0.5,
        );
        const line = new Line(
          new BufferGeometry().setFromPoints([
            new Vector3(fromPos[0], fromPos[1], fromPos[2]),
            mid,
            new Vector3(toPos[0], toPos[1], toPos[2]),
          ]),
          new LineBasicMaterial({ color: 0x3bc9db }),
        );
        asiArcs.add(line);
      }
    }
    const level = Math.min(3, view.climate.level);
    cone.material.opacity = 0.12 + level * 0.08;
  }

  function resize(): void {
    const rect = container.getBoundingClientRect();
    const w = Math.max(1, rect.width);
    const h = Math.max(1, rect.height);
    renderer.setSize(w, h, false);
    renderer.domElement.style.width = `${w}px`;
    renderer.domElement.style.height = `${h}px`;
    camera.aspect = w / h;
    camera.updateProjectionMatrix();
  }
  const observer = new ResizeObserver(resize);
  observer.observe(container);
  resize();

  // DOM labels positioned over the canvas.
  const labels = new Map<NodeKey, HTMLElement>();
  for (const key of Object.keys(NODE_POSITIONS) as NodeKey[]) {
    const el = document.createElement('span');
    el.className = 'orbit-label';
    el.textContent = label(key);
    container.appendChild(el);
    labels.set(key, el);
  }

  let frame = 0;
  const tmp = new Vector3();
  const loop = (t: number): void => {
    frame = requestAnimationFrame(loop);
    moonPivot.rotation.y = t * 0.00005;
    controls.update();
    renderer.render(scene, camera);
    const rect = container.getBoundingClientRect();
    for (const [key, el] of labels) {
      tmp.set(...NODE_POSITIONS[key]).project(camera);
      el.style.left = `${((tmp.x + 1) / 2) * rect.width}px`;
      el.style.top = `${((1 - tmp.y) / 2) * rect.height - 14}px`;
      el.style.display = showNode(key) && tmp.z < 1 ? 'block' : 'none';
    }
  };
  update(initial);
  frame = requestAnimationFrame(loop);

  return {
    update,
    dispose(): void {
      disposed = true;
      cancelAnimationFrame(frame);
      observer.disconnect();
      controls.dispose();
      marsTexture.dispose();
      marsBody.material.dispose();
      marsBody.geometry.dispose();
      marsOrbit.material.dispose();
      marsOrbit.geometry.dispose();
      transfer.material.dispose();
      transfer.geometry.dispose();
      saturnBody.material.dispose();
      saturnBody.geometry.dispose();
      saturnRings.material.dispose();
      saturnRings.geometry.dispose();
      titanBody.material.dispose();
      titanBody.geometry.dispose();
      titanTexture.dispose();
      titanOrbit.material.dispose();
      titanOrbit.geometry.dispose();
      titanTransfer.material.dispose();
      titanTransfer.geometry.dispose();
      ceresBody.material.dispose();
      ceresBody.geometry.dispose();
      ceresBeltRing.material.dispose();
      ceresBeltRing.geometry.dispose();
      ceresOrbit.material.dispose();
      ceresOrbit.geometry.dispose();
      ceresTransfer.material.dispose();
      ceresTransfer.geometry.dispose();
      jupiterBody.material.dispose();
      jupiterBody.geometry.dispose();
      europaBody.material.dispose();
      europaBody.geometry.dispose();
      jovianFlybyOrbit.material.dispose();
      jovianFlybyOrbit.geometry.dispose();
      europaTransfer.material.dispose();
      europaTransfer.geometry.dispose();
      outerScene.traverse((object) => {
        if (object instanceof Mesh || object instanceof Line) {
          object.geometry.dispose();
          object.material.dispose();
        }
      });
      for (const child of satellites.children) {
        if (child instanceof Mesh) {
          child.geometry.dispose();
          child.material.dispose();
        }
      }
      for (const child of asiArcs.children) {
        if (child instanceof Line) {
          child.geometry.dispose();
          child.material.dispose();
        }
      }
      renderer.dispose();
      renderer.domElement.remove();
      for (const el of labels.values()) el.remove();
    },
  };
}
