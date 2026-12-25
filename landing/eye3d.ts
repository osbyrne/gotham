import * as THREE from "three";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";

export interface MountEye3DOptions {
  readonly modelUrl?: string;
  readonly onReady?: () => void;
  readonly onError?: (error: unknown) => void;
}

const DEFAULT_MODEL_URL = "/gotham-eye.glb";
const MAX_GAZE_ANGLE = Math.PI / 2; // 90 deg at the viewport edges
const DAMPING = 11;
const FORWARD = new THREE.Vector3(0, 0, 1);

function createStudioEnvironment(renderer: THREE.WebGLRenderer): THREE.Texture {
  const pmrem = new THREE.PMREMGenerator(renderer);
  pmrem.compileEquirectangularShader();

  const envScene = new THREE.Scene();
  envScene.background = new THREE.Color(0x181c22);

  const addPanel = (
    color: number,
    intensity: number,
    width: number,
    height: number,
    pos: [number, number, number],
  ) => {
    const geo = new THREE.PlaneGeometry(width, height);
    const mat = new THREE.MeshBasicMaterial({
      color: new THREE.Color(color).multiplyScalar(intensity),
      side: THREE.DoubleSide,
    });
    const mesh = new THREE.Mesh(geo, mat);
    mesh.position.set(pos[0], pos[1], pos[2]);
    mesh.lookAt(0, 0, 0);
    envScene.add(mesh);
  };

  // Match Blender's CorneaCatchlight, CorneaSparkle, and WetEnvironmentStrip
  // Blender (X, Y, Z) -> Three.js (X, Z, -Y)
  addPanel(0xfffcf5, 5.5, 0.95, 0.95, [-1.85, 1.85, 3.85]); // CorneaCatchlight (upper-left square)
  addPanel(0xe6f5ff, 4.5, 0.24, 0.24, [1.65, -1.35, 3.85]); // CorneaSparkle (lower-right pinpoint)
  addPanel(0xd9ebff, 2.2, 4.2, 0.85, [0.3, 3.4, 2.5]); // WetEnvironmentStrip (top curved strip)
  addPanel(0xffe0d1, 1.6, 2.4, 2.4, [2.3, 1.2, -2.3]); // RimLight_Right
  addPanel(0xd1e6ff, 0.9, 2.4, 2.4, [-2.6, -1.4, -2.2]); // RimLight_Left

  const target = pmrem.fromScene(envScene, 0.02);

  envScene.traverse((obj) => {
    if (obj instanceof THREE.Mesh) {
      obj.geometry.dispose();
      if (Array.isArray(obj.material)) {
        for (const m of obj.material) m.dispose();
      } else {
        obj.material.dispose();
      }
    }
  });
  pmrem.dispose();

  return target.texture;
}

function configureEyeMaterials(root: THREE.Object3D): void {
  root.traverse((obj) => {
    if (!(obj instanceof THREE.Mesh)) return;

    const name = obj.name;
    const mat = obj.material;

    if (name === "PupilCavity") {
      obj.renderOrder = 0;
      if (mat instanceof THREE.MeshStandardMaterial) {
        mat.color.setHex(0x000000);
        mat.roughness = 1;
        mat.metalness = 0;
        mat.envMapIntensity = 0;
      }
      return;
    }

    if (name === "IrisDeep") {
      obj.renderOrder = 1;
      if (mat instanceof THREE.MeshStandardMaterial) {
        mat.transparent = false;
        mat.roughness = 0.45;
        mat.envMapIntensity = 0.35;
      }
      return;
    }

    if (name === "IrisStroma") {
      obj.renderOrder = 2;
      if (mat instanceof THREE.MeshStandardMaterial) {
        mat.transparent = true;
        mat.depthWrite = false;
        mat.roughness = 0.36;
        mat.envMapIntensity = 0.45;
      }
      return;
    }

    if (name === "ScleraCore") {
      obj.renderOrder = 3;
      if (mat instanceof THREE.MeshStandardMaterial) {
        mat.vertexColors = true;
        mat.transparent = true;
        mat.depthWrite = true;
        mat.roughness = 0.26;
        mat.envMapIntensity = 0.5;
      }
      return;
    }

    if (name === "ConjunctivaCapillaries") {
      obj.renderOrder = 4;
      if (mat instanceof THREE.MeshStandardMaterial) {
        mat.vertexColors = true;
        mat.transparent = true;
        mat.depthWrite = false;
        mat.roughness = 0.16;
        mat.envMapIntensity = 0.6;
        mat.polygonOffset = true;
        mat.polygonOffsetFactor = -1;
      }
      return;
    }

    if (name === "WetOuterShell") {
      obj.renderOrder = 5;
      if (Array.isArray(mat)) {
        for (const m of mat) m.dispose();
      } else if (mat) {
        mat.dispose();
      }
      // Pure specular/clearcoat cornea dome layered additively in RGB only
      // (blendSrcAlpha = ZeroFactor prevents WetOuterShell from writing opaque
      // black alpha pixels outside ScleraCore's silhouette)
      obj.material = new THREE.MeshPhysicalMaterial({
        color: 0x000000,
        roughness: 0.014,
        metalness: 0,
        ior: 1.376,
        reflectivity: 1,
        clearcoat: 1,
        clearcoatRoughness: 0.01,
        envMapIntensity: 1.35,
        transparent: true,
        opacity: 1,
        blending: THREE.CustomBlending,
        blendEquation: THREE.AddEquation,
        blendSrc: THREE.OneFactor,
        blendDst: THREE.OneFactor,
        blendEquationAlpha: THREE.AddEquation,
        blendSrcAlpha: THREE.ZeroFactor,
        blendDstAlpha: THREE.OneFactor,
        depthWrite: false,
      });
    }
  });
}

function disposeObjectTree(root: THREE.Object3D): void {
  root.traverse((obj) => {
    if (!(obj instanceof THREE.Mesh)) return;
    obj.geometry.dispose();
    const mats = Array.isArray(obj.material) ? obj.material : [obj.material];
    for (const m of mats) {
      if (!m) continue;
      for (const value of Object.values(m)) {
        if (value instanceof THREE.Texture) {
          value.dispose();
        }
      }
      m.dispose();
    }
  });
}

export function mountEye3D(canvas: HTMLCanvasElement, options: MountEye3DOptions = {}): () => void {
  const modelUrl = options.modelUrl ?? DEFAULT_MODEL_URL;
  let disposed = false;
  let rafId = 0;

  let renderer: THREE.WebGLRenderer;
  try {
    renderer = new THREE.WebGLRenderer({
      canvas,
      alpha: true,
      antialias: true,
      powerPreference: "high-performance",
    });
  } catch (error) {
    options.onError?.(error);
    return () => {};
  }

  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.05;
  renderer.setClearColor(0x000000, 0);

  const scene = new THREE.Scene();
  const envTexture = createStudioEnvironment(renderer);
  scene.environment = envTexture;

  // Match Blender HeroCamera (85mm lens on 36mm square sensor => ~23.91 deg vertical FOV)
  const camera = new THREE.PerspectiveCamera(24, 1, 0.1, 30);
  camera.position.set(0, 0, 5.55);
  camera.lookAt(0, 0, 0);

  // Studio lights mirroring gotham-eye.blend
  const ambient = new THREE.HemisphereLight(0xf5f8ff, 0x261d1c, 0.55);
  scene.add(ambient);

  const keyLight = new THREE.DirectionalLight(0xfffaf0, 2.5);
  keyLight.position.set(-2.75, 2.15, 2.15);
  scene.add(keyLight);

  const fillLight = new THREE.DirectionalLight(0xdbeaff, 0.75);
  fillLight.position.set(2.8, -1.6, 2.6);
  scene.add(fillLight);

  const rimRight = new THREE.DirectionalLight(0xffe0d1, 1.5);
  rimRight.position.set(2.3, 1.2, -2.3);
  scene.add(rimRight);

  const rimLeft = new THREE.DirectionalLight(0xd1e6ff, 0.55);
  rimLeft.position.set(-2.6, -1.4, -2.2);
  scene.add(rimLeft);

  const syncSize = () => {
    const rect = canvas.getBoundingClientRect();
    const width = Math.max(1, Math.round(rect.width || canvas.clientWidth || 144));
    const height = Math.max(1, Math.round(rect.height || canvas.clientHeight || 144));
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    renderer.setPixelRatio(dpr);
    renderer.setSize(width, height, false);
    camera.aspect = width / height;
    camera.updateProjectionMatrix();
  };
  syncSize();

  const reducedMotionQuery = window.matchMedia("(prefers-reduced-motion: reduce)");
  let reducedMotion = reducedMotionQuery.matches;

  let eyeRoot: THREE.Object3D | null = null;
  let loadedScene: THREE.Object3D | null = null;
  const targetQuat = new THREE.Quaternion();
  const currentQuat = new THREE.Quaternion();
  const gazeDir = new THREE.Vector3(0, 0, 1);
  let lastTime = performance.now();

  const renderFrame = () => {
    if (disposed) return;
    renderer.render(scene, camera);
  };

  const onPointerMove = (event: PointerEvent) => {
    if (reducedMotion) return;
    const rect = canvas.getBoundingClientRect();
    if (rect.width === 0 || rect.height === 0) return;

    const cx = rect.left + rect.width / 2;
    const cy = rect.top + rect.height / 2;
    const dx = event.clientX - cx;
    const dy = event.clientY - cy;

    const edgeX = Math.max(dx < 0 ? cx : window.innerWidth - cx, 1);
    const edgeY = Math.max(dy < 0 ? cy : window.innerHeight - cy, 1);
    const nx = Math.max(-1, Math.min(1, dx / edgeX));
    const ny = Math.max(-1, Math.min(1, dy / edgeY));

    const mag = Math.hypot(nx, ny);
    if (mag < 1e-4) {
      targetQuat.identity();
      return;
    }

    const edgeProgress = Math.min(1, Math.max(Math.abs(nx), Math.abs(ny)));
    const angle = edgeProgress * MAX_GAZE_ANGLE;
    const sinA = Math.sin(angle);
    const cosA = Math.cos(angle);

    gazeDir.set((nx / mag) * sinA, (-ny / mag) * sinA, cosA).normalize();
    targetQuat.setFromUnitVectors(FORWARD, gazeDir);
  };

  const resetGaze = () => {
    targetQuat.identity();
  };

  const onReducedMotionChange = (event: MediaQueryListEvent) => {
    reducedMotion = event.matches;
    if (reducedMotion) {
      targetQuat.identity();
      currentQuat.identity();
      if (eyeRoot) {
        eyeRoot.quaternion.identity();
      }
      renderFrame();
    }
  };

  const resizeObserver =
    typeof ResizeObserver !== "undefined"
      ? new ResizeObserver(() => {
          syncSize();
          renderFrame();
        })
      : null;
  resizeObserver?.observe(canvas);

  window.addEventListener("pointermove", onPointerMove, { passive: true });
  document.documentElement.addEventListener("pointerleave", resetGaze, { passive: true });
  window.addEventListener("blur", resetGaze);
  reducedMotionQuery.addEventListener("change", onReducedMotionChange);

  const tick = (now: number) => {
    if (disposed) return;
    rafId = window.requestAnimationFrame(tick);

    if (document.hidden || !eyeRoot) {
      lastTime = now;
      return;
    }

    const dt = Math.min((now - lastTime) / 1000, 0.1);
    lastTime = now;

    if (!reducedMotion) {
      const alpha = 1 - Math.exp(-DAMPING * dt);
      currentQuat.slerp(targetQuat, alpha);
      eyeRoot.quaternion.copy(currentQuat);
    }

    renderer.render(scene, camera);
  };

  const loader = new GLTFLoader();
  loader.load(
    modelUrl,
    (gltf) => {
      if (disposed) {
        disposeObjectTree(gltf.scene);
        return;
      }

      loadedScene = gltf.scene;
      configureEyeMaterials(loadedScene);

      eyeRoot = loadedScene.getObjectByName("EyeRoot") ?? loadedScene;
      scene.add(loadedScene);

      renderFrame();
      options.onReady?.();

      if (!reducedMotion) {
        lastTime = performance.now();
        rafId = window.requestAnimationFrame(tick);
      }
    },
    undefined,
    (error) => {
      if (!disposed) {
        options.onError?.(error);
      }
    },
  );

  return () => {
    disposed = true;
    if (rafId) window.cancelAnimationFrame(rafId);
    resizeObserver?.disconnect();
    window.removeEventListener("pointermove", onPointerMove);
    document.documentElement.removeEventListener("pointerleave", resetGaze);
    window.removeEventListener("blur", resetGaze);
    reducedMotionQuery.removeEventListener("change", onReducedMotionChange);
    if (loadedScene) {
      scene.remove(loadedScene);
      disposeObjectTree(loadedScene);
    }
    envTexture.dispose();
    renderer.dispose();
  };
}
