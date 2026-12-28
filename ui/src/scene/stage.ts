import {
  AdditiveBlending, Color, DirectionalLight, DoubleSide,
  Group, HalfFloatType, Mesh, MeshBasicMaterial, NeutralToneMapping, PCFSoftShadowMap, PerspectiveCamera, PMREMGenerator,
  Quaternion, Raycaster, RingGeometry, Scene, Vector2, Vector3, WebGLRenderer, WebGLRenderTarget,
} from "three";
import { EffectComposer } from "three/examples/jsm/postprocessing/EffectComposer.js";
import { OutputPass } from "three/examples/jsm/postprocessing/OutputPass.js";
import { RenderPass } from "three/examples/jsm/postprocessing/RenderPass.js";
import { ShaderPass } from "three/examples/jsm/postprocessing/ShaderPass.js";
import { UnrealBloomPass } from "three/examples/jsm/postprocessing/UnrealBloomPass.js";
import { hueAt, type Light } from "../light";
import { toLamps, type Rgb } from "../liveLights";
import { PAD_KEYS, type PadKey } from "../types";
import { LEDS } from "./acrylic";
import { createBody, SWITCH, type Body } from "./body";
import { createKeycap, type Keycap } from "./keycap";
import type { Hold } from "./cable";
import type { Parts } from "./parts";
import { createSpace } from "./space";
import { Spring } from "./spring";
import { createStudio } from "./studio";
import { zoomBy } from "./zoom";

/** Key travel: 3.6 mm. */
const TRAVEL = 0.19;
const X_AXIS = new Vector3(1, 0, 0);
const Y_AXIS = new Vector3(0, 1, 0);
const FRONT = new Quaternion()
  .setFromAxisAngle(X_AXIS, 0.72)
  .multiply(new Quaternion().setFromAxisAngle(Y_AXIS, -0.42));

/**
 * Limits the brightness of each pixel before the glow effect. The glow effect
 * would spread one extreme or invalid pixel across the full picture.
 */
const LIMIT = {
  uniforms: { tDiffuse: { value: null } },
  vertexShader: /* glsl */ `
    varying vec2 at;
    void main() {
      at = uv;
      gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
    }`,
  fragmentShader: /* glsl */ `
    uniform sampler2D tDiffuse;
    varying vec2 at;
    void main() {
      vec4 color = texture2D(tDiffuse, at);
      bool invalid = any(isnan(color)) || any(isinf(color));
      gl_FragColor = invalid ? vec4(vec3(0.5), 1.0) : min(color, vec4(4.0));
    }`,
};

export type Mood = "done" | "failed" | "saved";
const MOODS: Record<Mood, string> = { done: "#7fd6a4", failed: "#ff5a4a", saved: "#f48024" };

interface KeyState {
  cap: Keycap;
  travel: Spring;
  lift: Spring;
  mood: Color;
  heat: number;
}

interface Handlers {
  select(key: PadKey): void;
  press(key: PadKey, down: boolean): void;
  /** The user pulled out the cable or connected it again. */
  plug(connected: boolean): void;
}

/**
 * Shows the pad in space. A drag turns the pad, or pulls the cable or its
 * plug. The wheel changes the zoom. A click on a key selects it.
 */
export class Stage {
  readonly #renderer: WebGLRenderer;
  readonly #composer: EffectComposer;
  readonly #scene = new Scene();
  readonly #camera = new PerspectiveCamera(32, 1, 0.1, 200);
  readonly #pad = new Group();
  readonly #space;
  readonly #keys = {} as Record<PadKey, KeyState>;
  readonly #calm = matchMedia("(prefers-reduced-motion: reduce)");
  readonly #handlers: Handlers;
  readonly #body: Body;

  readonly #spin = new Vector2();
  readonly #shift = new Spring(0, 60, 14);
  readonly #zoom = new Spring(1, 60, 14);
  readonly #kick = new Spring(0, 90, 9);
  readonly #tip = new Spring(0, 90, 9);
  /** The zoom that the user selects with the wheel. */
  #near = 1;
  /** The user holds the cable. */
  #held = false;
  #home: Quaternion | null = null;
  #flash = 0;
  #light: Light;
  /** The colors of the real lights. Without them, the model shows `#light`. */
  #live: Rgb[] | null = null;
  #rings: { mesh: Mesh; age: number }[] = [];
  #drag: { x: number; y: number; moved: boolean; key: PadKey | null } | null = null;
  #time = 0;
  #last = 0;
  #slow = 0;
  #panel = 0;
  #panelWidth = 380;

  constructor(canvas: HTMLCanvasElement, parts: Parts, light: Light, handlers: Handlers) {
    this.#body = createBody(parts, (connected) => handlers.plug(connected));
    this.#handlers = handlers;
    this.#light = light;
    this.#renderer = new WebGLRenderer({ canvas, powerPreference: "low-power" });
    const ratio = Math.min(devicePixelRatio, 2);
    this.#renderer.setPixelRatio(ratio);
    this.#renderer.shadowMap.enabled = true;
    this.#renderer.shadowMap.type = PCFSoftShadowMap;
    this.#renderer.toneMapping = NeutralToneMapping;

    const environment = new PMREMGenerator(this.#renderer);
    this.#scene.environment = environment.fromScene(createStudio(), 0.02).texture;
    this.#scene.environmentIntensity = 0.47;
    environment.dispose();

    const sun = new DirectionalLight("#fff6ea", 1.25);
    sun.position.set(-3, 7, 3.5);
    sun.castShadow = true;
    sun.shadow.mapSize.set(2048, 2048);
    sun.shadow.radius = 5;
    sun.shadow.normalBias = 0.02;
    Object.assign(sun.shadow.camera, { left: -2.6, right: 2.6, top: 2.6, bottom: -2.6, near: 1, far: 16 });
    const rim = new DirectionalLight("#8fd0e6", 0.7);
    rim.position.set(5, 1.5, -6);
    this.#space = createSpace(ratio);
    this.#scene.add(sun, rim, this.#space.group, this.#pad);

    PAD_KEYS.forEach((key, i) => {
      const cap = createKeycap(key, parts, this.#body.keyLights[i]!);
      cap.group.position.set(i - 1, SWITCH, 0);
      this.#pad.add(cap.group);
      this.#keys[key] = {
        cap,
        travel: new Spring(0, 1400, 34),
        lift: new Spring(0, 160, 13),
        mood: new Color(),
        heat: 0,
      };
    });
    this.#pad.add(this.#body.group);
    this.#pad.quaternion.copy(FRONT);

    const target = new WebGLRenderTarget(1, 1, { type: HalfFloatType, samples: 4 });
    this.#composer = new EffectComposer(this.#renderer, target);
    this.#composer.addPass(new RenderPass(this.#scene, this.#camera));
    this.#composer.addPass(new ShaderPass(LIMIT));
    this.#composer.addPass(new UnrealBloomPass(new Vector2(1, 1), 0.2, 0.7, 0.95));
    this.#composer.addPass(new OutputPass());

    this.#listen(canvas);
    this.#resize();
    this.#renderer.setAnimationLoop((now) => this.#frame(now));
  }

  /** Lifts the selected key and moves the pad away from the panel. */
  select(key: PadKey | null): void {
    for (const name of PAD_KEYS) this.#keys[name].lift.target = name === key ? 0.16 : 0;
    this.#panel = key ? 1 : 0;
    this.#aim();
    this.#layout();
    if (key) this.faceFront();
  }

  /** The model stays in the center of the area next to the panel. */
  set panelWidth(width: number) {
    this.#panelWidth = width;
    this.#layout();
  }

  /** Turns the pad to its initial position. */
  faceFront(): void {
    this.#spin.set(0, 0);
    this.#home = FRONT;
  }

  /** Turns the pad to its initial position, sets the initial zoom and connects the cable. */
  resetView(): void {
    this.#near = 1;
    this.#aim();
    this.#body.cable.plug.connect();
    this.faceFront();
  }

  press(key: PadKey, down: boolean): void {
    const state = this.#keys[key];
    if ((state.travel.target !== 0) === down) return;
    state.travel.target = down ? 1 : 0;
    if (!down) return;
    this.#flash = 1;
    if (this.#calm.matches) return;
    // Nothing holds the pad in space. Thus each press moves it a small distance.
    this.#kick.velocity -= 1.5;
    this.#tip.velocity += (PAD_KEYS.indexOf(key) - 1) * -1.1;
  }

  setLight(light: Light): void {
    this.#light = light;
  }

  /** Shows the colors of the real lights. `null` goes back to the light of the model. */
  setLiveLights(colors: Rgb[] | null): void {
    this.#live = colors && toLamps(colors, LEDS.length);
  }

  /** Shows a result as a light in the key. Each result has its color. */
  react(key: PadKey, mood: Mood): void {
    const state = this.#keys[key];
    state.mood.set(MOODS[mood]);
    state.heat = 1;
    if (mood !== "saved" || this.#calm.matches) return;
    state.lift.velocity += 3.2;
    const mesh = new Mesh(
      new RingGeometry(0.96, 1, 96),
      new MeshBasicMaterial({
        color: new Color(MOODS.saved).multiplyScalar(2),
        transparent: true,
        blending: AdditiveBlending,
        side: DoubleSide,
        depthWrite: false,
      }),
    );
    mesh.rotation.x = -Math.PI / 2;
    mesh.position.set(PAD_KEYS.indexOf(key) - 1, 0.3, 0);
    this.#pad.add(mesh);
    this.#rings.push({ mesh, age: 0 });
  }

  #listen(canvas: HTMLCanvasElement): void {
    addEventListener("resize", () => this.#resize());
    canvas.addEventListener("pointerdown", (e) => {
      if (e.button !== 0) return;
      canvas.setPointerCapture(e.pointerId);
      if (this.#grab(e)) {
        canvas.style.cursor = "grabbing";
        return;
      }
      const key = this.#pick(e);
      this.#drag = { x: e.clientX, y: e.clientY, moved: false, key };
      this.#home = null;
      this.#spin.set(0, 0);
      if (key) this.#handlers.press(key, true);
    });
    canvas.addEventListener("pointermove", (e) => {
      if (this.#held) {
        this.#pull(e);
        return;
      }
      const drag = this.#drag;
      if (!drag) {
        canvas.style.cursor = this.#pick(e) ? "pointer" : "grab";
        return;
      }
      const dx = e.clientX - drag.x;
      const dy = e.clientY - drag.y;
      if (!drag.moved && Math.hypot(dx, dy) < 5) return;
      if (!drag.moved && drag.key) this.#handlers.press(drag.key, false);
      drag.moved = true;
      drag.x = e.clientX;
      drag.y = e.clientY;
      canvas.style.cursor = "grabbing";
      this.#rotate(dx * 0.008, dy * 0.008);
      this.#spin.set(dx * 0.35, dy * 0.35).clampLength(0, 9);
    });
    const end = (cancelled: boolean) => {
      this.#held = false;
      this.#body.cable.release();
      const drag = this.#drag;
      this.#drag = null;
      canvas.style.cursor = "grab";
      if (!drag?.key || drag.moved) return;
      this.#handlers.press(drag.key, false);
      if (!cancelled) this.#handlers.select(drag.key);
    };
    canvas.addEventListener("pointerup", () => end(false));
    canvas.addEventListener("pointercancel", () => end(true));
    canvas.addEventListener("dblclick", (e) => {
      if (!this.#pick(e) && !this.#cableAt(e)) this.resetView();
    });
    canvas.addEventListener(
      "wheel",
      (e) => {
        e.preventDefault();
        this.#near = zoomBy(this.#near, e);
        this.#aim();
      },
      { passive: false },
    );
  }

  /** Sets the zoom from the wheel and from the panel. */
  #aim(): void {
    this.#zoom.target = this.#near * (this.#panel ? 1.12 : 1);
  }

  #ray(e: MouseEvent): Raycaster {
    const pointer = new Vector2((e.clientX / innerWidth) * 2 - 1, 1 - (e.clientY / innerHeight) * 2);
    const ray = new Raycaster();
    ray.setFromCamera(pointer, this.#camera);
    return ray;
  }

  /** Finds the cable below the pointer, but not if the pad is in front of it. */
  #cableAt(e: MouseEvent): Hold | null {
    const caster = this.#ray(e);
    const hold = this.#body.cable.find(caster.ray);
    if (!hold) return null;
    const pad = caster.intersectObject(this.#pad, true)[0];
    return pad && pad.distance < caster.ray.origin.distanceTo(hold.point) ? null : hold;
  }

  #grab(e: PointerEvent): boolean {
    const hold = this.#cableAt(e);
    if (!hold) return false;
    this.#held = true;
    this.#body.cable.grab(hold);
    this.#home = null;
    this.#spin.set(0, 0);
    return true;
  }

  #pull(e: PointerEvent): void {
    this.#body.cable.pull(this.#ray(e).ray, this.#camera.getWorldDirection(new Vector3()));
  }

  #pick(e: MouseEvent): PadKey | null {
    const ray = this.#ray(e);
    // Include the case. If not, the user can click a key that is behind it.
    const hit = ray.intersectObject(this.#pad, true)[0];
    return (hit?.object.userData.key as PadKey | undefined) ?? this.#parentKey(hit?.object.parent);
  }

  #parentKey(parent: unknown): PadKey | null {
    return PAD_KEYS.find((key) => this.#keys[key].cap.group === parent) ?? null;
  }

  #rotate(yaw: number, pitch: number): void {
    const turn = new Quaternion().setFromAxisAngle(Y_AXIS, yaw);
    turn.multiply(new Quaternion().setFromAxisAngle(X_AXIS, pitch));
    this.#pad.quaternion.premultiply(turn).normalize();
  }

  #resize(): void {
    this.#renderer.setSize(innerWidth, innerHeight, false);
    this.#composer.setPixelRatio(this.#renderer.getPixelRatio());
    this.#composer.setSize(innerWidth, innerHeight);
    this.#camera.aspect = innerWidth / innerHeight;
    this.#layout();
  }

  /** Moves the pad to the center of the area that the panel does not use. */
  #layout(): void {
    this.#shift.target = this.#panel * Math.min(0.5, (this.#panelWidth + 20) / innerWidth);
  }

  /** Decreases the resolution one time if there are less than 40 frames in a second. */
  #easeOff(elapsed: number): void {
    if (this.#renderer.getPixelRatio() <= 1) return;
    this.#slow = elapsed > 25 ? this.#slow + 1 : Math.max(0, this.#slow - 1);
    if (this.#slow < 90) return;
    this.#renderer.setPixelRatio(1);
    this.#resize();
  }

  #frame(now: number): void {
    // After a pause, for example a hidden window, do not make up for the lost time.
    const elapsed = now - this.#last;
    const dt = Math.min(0.05, elapsed / 1000);
    this.#last = now;
    if (document.hidden) return;
    this.#time += dt;
    this.#easeOff(elapsed);
    const calm = this.#calm.matches;

    if (this.#home) {
      this.#pad.quaternion.slerp(this.#home, 1 - Math.exp(-7 * dt));
      if (this.#pad.quaternion.angleTo(this.#home) < 0.002) this.#home = null;
    } else if (!this.#drag) {
      this.#rotate(this.#spin.x * dt, this.#spin.y * dt);
      this.#spin.multiplyScalar(Math.exp(-1.5 * dt));
    } else {
      this.#spin.multiplyScalar(Math.exp(-14 * dt));
    }

    const float = calm ? 0 : Math.sin(this.#time * 0.9) * 0.045;
    this.#pad.position.y = float + this.#kick.step(dt);
    this.#pad.position.z = this.#kick.value * 0.6;
    this.#pad.position.x = this.#tip.step(dt) * 0.4;

    this.#body.cable.step(dt, calm ? 30 : undefined);

    this.#flash *= Math.exp(-5 * dt);
    // A slow change of color is not motion. Thus it continues with reduced motion.
    if (this.#live) this.#body.copy(this.#live, dt);
    else this.#body.glow(hueAt(this.#light, this.#time), dt, this.#flash);
    for (const key of PAD_KEYS) {
      const state = this.#keys[key];
      const down = Math.max(-0.12, state.travel.step(dt)) * TRAVEL;
      state.cap.group.position.y = SWITCH + state.lift.step(dt) - down;
      state.heat *= Math.exp(-2.2 * dt);
      state.cap.glow.copy(state.mood).multiplyScalar(state.heat * 0.7);
    }

    this.#rings = this.#rings.filter((ring) => {
      ring.age += dt * 1.3;
      const { mesh } = ring;
      const material = mesh.material as MeshBasicMaterial;
      mesh.scale.setScalar(0.4 + (1 - (1 - ring.age) ** 3) * 3.4);
      material.opacity = Math.max(0, 1 - ring.age) ** 1.5;
      if (ring.age < 1) return true;
      this.#pad.remove(mesh);
      mesh.geometry.dispose();
      material.dispose();
      return false;
    });

    this.#space.update(calm ? 0 : this.#time);
    const fit = Math.max(1, 1.35 / this.#camera.aspect);
    this.#camera.position.set(0, 0.1, (8.7 * fit) / this.#zoom.step(dt));
    this.#camera.setViewOffset(
      innerWidth, innerHeight, (this.#shift.step(dt) * innerWidth) / 2, 0, innerWidth, innerHeight,
    );
    this.#composer.render(dt);
  }
}
