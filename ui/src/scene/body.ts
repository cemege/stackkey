import {
  BoxGeometry, CircleGeometry, Color, CylinderGeometry, ExtrudeGeometry, Group, Mesh,
  MeshPhysicalMaterial, MeshStandardMaterial, PointLight, Shape, Vector3, type BufferGeometry, type Material,
} from "three";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";
import { createCable } from "./cable";

// Proportions measured from photos of a real V2. One unit is one key pitch.
const WIDTH = 3.62;
const DEPTH = 1.8;
const HEIGHT = 0.72;
/** Height of the switch housings that show between case and keycap. */
export const SWITCH = 0.31;

/** One light under each key and one at either end, all showing the same colour. */
const LEDS = [
  new Vector3(-1, 0, 0.42),
  new Vector3(0, 0, 0.42),
  new Vector3(1, 0, 0.42),
  new Vector3(-1.45, -0.55, 0.3),
  new Vector3(1.45, -0.55, 0.3),
];
/** One trip through all colours, timed from a video of the real pad. */
const CYCLE = 43.2;

export interface Body {
  group: Group;
  /** Moves the light colours on; `boost` is a short flash after a press. */
  glow(time: number, boost: number): void;
}

/** A plate with rounded corners, lying flat with its top at y = 0. */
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

/**
 * Frosted acrylic lit from inside. Each light adds a soft pool of colour that
 * fades with distance, which reads like light scattering through the case and
 * is far cheaper than tracing it.
 */
function frosted(light: Color): MeshPhysicalMaterial {
  const material = new MeshPhysicalMaterial({
    color: "#7b888e",
    roughness: 0.62,
    clearcoat: 0.25,
    clearcoatRoughness: 0.55,
  });
  material.onBeforeCompile = (shader) => {
    shader.uniforms.ledPosition = { value: LEDS };
    shader.uniforms.ledColor = { value: light };
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nvarying vec3 inside;")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\ninside = position;");
    shader.fragmentShader = shader.fragmentShader
      .replace(
        "#include <common>",
        `#include <common>
        varying vec3 inside;
        uniform vec3 ledPosition[${LEDS.length}];
        uniform vec3 ledColor;`,
      )
      .replace(
        "#include <emissivemap_fragment>",
        `#include <emissivemap_fragment>
        for (int i = 0; i < ${LEDS.length}; i++) {
          vec3 away = inside - ledPosition[i];
          float d = dot(away, away);
          // Close to a light the case burns out to white, as it does for the eye.
          totalEmissiveRadiance += ledColor * 0.12 / (0.2 + d * 1.1) + (0.35 + ledColor) * 0.012 / (0.025 + d);
        }`,
      );
  };
  return material;
}

/** Everything but the keycaps. The top of the case is at y = 0. */
export function createBody(): Body {
  const group = new Group();
  const add = (geometry: BufferGeometry, material: Material, x: number, y: number, z: number) => {
    const mesh = new Mesh(geometry, material);
    mesh.position.set(x, y, z);
    group.add(mesh);
    return mesh;
  };

  const light = new Color();
  const case_ = frosted(light);
  add(plate(WIDTH, DEPTH, HEIGHT - 0.03, 0.1), case_, 0, 0, 0);
  // The lid is a separate, slightly smaller part screwed on from below.
  add(plate(WIDTH - 0.14, DEPTH - 0.14, 0.06, 0.06), case_, 0, -HEIGHT + 0.06, 0);

  const steel = new MeshStandardMaterial({ color: "#aeb4b8", metalness: 1, roughness: 0.3 });
  const black = new MeshStandardMaterial({ color: "#0b0c0e", roughness: 0.6 });
  const foot = new MeshPhysicalMaterial({ color: "#d3dde0", roughness: 0.35, clearcoat: 0.5 });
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
  // Pinhole in front of the reset button.
  add(new CircleGeometry(0.042, 24), black, -0.45, under - 0.002, 0.18).rotation.x = Math.PI / 2;

  // USB-C sits in a notch on the back edge, behind the V key.
  const back = -DEPTH / 2;
  add(new BoxGeometry(0.58, 0.3, 0.02), black, 1.1, -0.44, back + 0.008);
  add(new RoundedBoxGeometry(0.47, 0.17, 0.05, 5, 0.08), steel, 1.1, -0.5, back + 0.01);
  add(new RoundedBoxGeometry(0.42, 0.12, 0.05, 5, 0.058), black, 1.1, -0.5, back + 0.007);

  const cable = createCable("#17181a");
  cable.position.set(1.1, -0.5, back);
  group.add(cable);

  const housing = new MeshPhysicalMaterial({
    color: "#e6eef0", roughness: 0.35, transparent: true, opacity: 0.38, depthWrite: false,
  });
  const quarter = Math.PI / 4;
  for (const x of [-1, 0, 1]) {
    add(new RoundedBoxGeometry(0.76, 0.07, 0.76, 3, 0.03), housing, x, 0.03, 0);
    add(new CylinderGeometry(0.37, 0.5, SWITCH - 0.07, 4).rotateY(quarter), housing, x, SWITCH / 2 + 0.03, 0);
    add(new RoundedBoxGeometry(0.4, SWITCH, 0.34, 2, 0.03), black, x, SWITCH / 2 + 0.05, 0);
  }

  const lamps = [-1, 0, 1].map((x) => {
    const lamp = new PointLight("#ffffff", 0, 2.2, 1.8);
    lamp.position.set(x, 0.16, 0.1);
    group.add(lamp);
    return lamp;
  });

  return {
    group,
    glow(time, boost) {
      const power = 1 + boost * 0.9;
      light.setHSL((0.4 + time / CYCLE) % 1, 1, 0.5).multiplyScalar(power);
      for (const lamp of lamps) {
        lamp.color.copy(light);
        lamp.intensity = 0.7;
      }
    },
  };
}
