import {
  BackSide, BoxGeometry, CircleGeometry, Color, CylinderGeometry, DoubleSide, ExtrudeGeometry, Group, Mesh,
  MeshPhysicalMaterial, MeshStandardMaterial, PointLight, Shape, SRGBColorSpace, type BufferGeometry, type Material,
} from "three";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";
import type { Rgb } from "../liveLights";
import { acrylic, DEPTH, HEIGHT, LEDS, NOTCH, WIDTH } from "./acrylic";
import { createCable, type Cable } from "./cable";
import type { Parts } from "./parts";

/** Distance from the case to the bottom of the keycap. */
export const SWITCH = 0.31;

export interface Body {
  group: Group;
  cable: Cable;
  /** The present color of the light at each key, from left to right. */
  keyLights: Color[];
  /**
   * Moves the light color to a hue in degrees. `null` is white. `boost` makes the
   * light brighter after a press. Without the cable there is no light.
   */
  glow(hue: number | null, dt: number, boost: number): void;
  /** Shows the colors of the real lights immediately. There is one for each of `LEDS`. */
  copy(colors: Rgb[], dt: number): void;
}

/** Makes a horizontal plate with round corners. Its top is at y = 0. */
function plate(width: number, depth: number, height: number, corner: number): BufferGeometry {
  const bevel = 0.018;
  const x = width / 2 - bevel;
  const y = depth / 2 - bevel;
  const shape = new Shape()
    .moveTo(-x + corner, -y)
    .lineTo(x - corner, -y).absarc(x - corner, -y + corner, corner, -Math.PI / 2, 0)
    .lineTo(x, y - corner).absarc(x - corner, y - corner, corner, 0, Math.PI / 2)
    .lineTo(-x + corner, y).absarc(-x + corner, y - corner, corner, Math.PI / 2, Math.PI)
    .lineTo(-x, -y + corner).absarc(-x + corner, -y + corner, corner, Math.PI, Math.PI * 1.5);
  return new ExtrudeGeometry(shape, {
    depth: height - 2 * bevel, bevelThickness: bevel, bevelSize: bevel, bevelSegments: 3, curveSegments: 10,
  })
    .rotateX(-Math.PI / 2)
    .translate(0, bevel - height, 0);
}

/** Clear plastic. Only its reflections and its edges are easy to see. */
function clear(light: Color): MeshPhysicalMaterial {
  const material = new MeshPhysicalMaterial({
    color: "#dfe9ec",
    roughness: 0.12,
    transparent: true,
    opacity: 0.2,
    depthWrite: false,
    side: DoubleSide,
    envMapIntensity: 1.6,
  });
  material.onBeforeCompile = (shader) => {
    shader.uniforms.ledColor = { value: light };
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nvarying float up;")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\nup = position.y;");
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", "#include <common>\nvarying float up;\nuniform vec3 ledColor;")
      .replace(
        "#include <opaque_fragment>",
        `float facing = min(abs(dot(normal, normalize(vViewPosition))), 1.0);
        // The light moves up in the plastic and goes out at the edges.
        outgoingLight += ledColor * (0.25 + 1.1 * pow(1.0 - facing, 2.0)) * exp(-3.5 * max(up, 0.0));
        diffuseColor.a = clamp(0.05 + 0.5 * pow(1.0 - facing, 2.5)
          + dot(totalSpecular, vec3(0.6)) + 0.4 * max(ledColor.r, max(ledColor.g, ledColor.b)) * exp(-5.0 * max(up, 0.0)), 0.0, 1.0);
        // Limit the reflections. One very bright pixel causes a large glow.
        outgoingLight = min(outgoingLight, vec3(2.0));
        #include <opaque_fragment>`,
      );
  };
  return material;
}

/**
 * Makes all parts other than the keycaps. The top of the case is at y = 0.
 * `plugged` tells if the cable is connected.
 */
export function createBody(parts: Parts, plugged: (connected: boolean) => void): Body {
  const group = new Group();
  const add = (geometry: BufferGeometry, material: Material, x: number, y: number, z: number) => {
    const mesh = new Mesh(geometry, material);
    mesh.position.set(x, y, z);
    mesh.castShadow = mesh.receiveShadow = !material.transparent;
    group.add(mesh);
    return mesh;
  };

  const lights = LEDS.map(() => new Color());
  const keyLights = [1, 2, 3].map(() => new Color());
  const target = new Color();
  let base: Color | null = null;
  /** Decreases from 1 to 0 after the user pulls out the cable. */
  let power = 1;
  const case_ = acrylic(lights);
  add(plate(WIDTH, DEPTH, HEIGHT - 0.03, 0.1), case_, 0, 0, 0);
  // The bottom cover is a different part and is a little smaller. It has screws.
  add(plate(WIDTH - 0.14, DEPTH - 0.14, 0.06, 0.06).translate(0, 0.06 - HEIGHT, 0), case_, 0, 0, 0);

  const steel = new MeshStandardMaterial({ color: "#aeb4b8", metalness: 1, roughness: 0.3 });
  const black = new MeshStandardMaterial({ color: "#0b0c0e", roughness: 0.6 });
  const foot = new MeshPhysicalMaterial({
    color: "#dbe6e9", roughness: 0.3, transparent: true, opacity: 0.22, depthWrite: false,
  });
  const under = -HEIGHT;
  for (const x of [-1, 1]) {
    for (const z of [-1, 1]) {
      const [sx, sz] = [x * (WIDTH / 2 - 0.2), z * (DEPTH / 2 - 0.2)];
      add(new CylinderGeometry(0.085, 0.085, 0.02, 28), steel, sx, under, sz);
      for (const turn of [0, Math.PI / 2]) {
        add(new BoxGeometry(0.1, 0.004, 0.022), black, sx, under - 0.01, sz).rotation.y = turn + 0.5;
      }
      add(new CylinderGeometry(0.15, 0.16, 0.035, 36), foot, x * (WIDTH / 2 - 0.44), under, z * (DEPTH / 2 - 0.45));
    }
  }
  // Small hole for the reset button.
  add(new CircleGeometry(0.042, 24), black, -0.45, under - 0.002, 0.18).rotation.x = Math.PI / 2;

  // The USB-C port is in an opening in the back wall, behind the V key.
  const back = -DEPTH / 2;
  const port = -0.5;
  const opening = HEIGHT - 0.07 + NOTCH.top;
  add(new BoxGeometry(NOTCH.half * 2, opening, 0.3), new MeshStandardMaterial({
    color: "#23282b", roughness: 0.5, side: BackSide,
  }), NOTCH.x, NOTCH.top - opening / 2, back + 0.153);
  add(new RoundedBoxGeometry(0.47, 0.17, 0.26, 5, 0.08), steel, NOTCH.x, port, back + 0.17);
  add(new RoundedBoxGeometry(0.42, 0.12, 0.1, 5, 0.049), black, NOTCH.x, port, back + 0.08);

  const cable = createCable("#17181a", plugged);
  cable.group.position.set(NOTCH.x, port, back);
  group.add(cable.group);

  const stem = new MeshPhysicalMaterial({ color: "#121316", roughness: 0.3 });
  for (const x of [-1, 0, 1]) {
    const housing = clear(keyLights[x + 1]!);
    add(parts.base, housing, x, 0, 0);
    add(parts.housing, housing, x, 0, 0);
    // The part of the stem that is in the clear housing.
    add(new RoundedBoxGeometry(0.38, 0.27, 0.3, 2, 0.02), stem, x, 0.2, 0);
  }

  const lamps = [-1, 0, 1].map((x) => {
    const lamp = new PointLight("#ffffff", 0, 2.2, 1.8);
    lamp.position.set(x, 0.16, 0.1);
    group.add(lamp);
    return lamp;
  });

  /** Each key gets most of its light from its own lamp and some from the lamps next to it. */
  const spread = () => {
    keyLights.forEach((light, i) => {
      light.copy(lights[i]!).add(lights[i + 2]!).multiplyScalar(0.15);
      light.add(target.copy(lights[i + 1]!).multiplyScalar(0.7));
      lamps[i]!.color.copy(light);
      lamps[i]!.intensity = 0.7;
    });
  };

  return {
    group,
    cable,
    keyLights,
    glow(hue, dt, boost) {
      // White uses the three lamps. Thus decrease it to the brightness of a color.
      if (!cable.plug.connected) target.setScalar(0);
      else if (hue === null) target.setScalar(0.5);
      else target.setHSL(hue / 360, 1, 0.5, SRGBColorSpace);
      base = base ? base.lerp(target, 1 - Math.exp((cable.plug.connected ? -6 : -22) * dt)) : target.clone();
      for (const light of lights) light.copy(base).multiplyScalar(1 + boost * 0.9);
      spread();
    },
    copy(colors, dt) {
      power = cable.plug.connected ? 1 : power * Math.exp(-22 * dt);
      lights.forEach((light, i) => light.setRGB(...colors[i]!).multiplyScalar(power));
      // After the last real color, `glow` starts from it.
      base = (base ?? new Color()).copy(lights[2]!);
      spread();
    },
  };
}
