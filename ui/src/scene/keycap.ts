import {
  BufferAttribute, CanvasTexture, Color, Group, Mesh, MeshPhysicalMaterial, SRGBColorSpace,
} from "three";
import type { PadKey } from "../types";
import { SWITCH } from "./body";
import type { Parts } from "./parts";

const CREAM = "#eae1c8";
/** Half of the width of the top face, which has the legend. */
const FACE = 0.354;

/** Load this font before you make a keycap. */
export const LEGEND_FONT = "700 1px 'Figtree Variable'";

function legend(key: PadKey): CanvasTexture {
  const size = 1024;
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = size;
  const g = canvas.getContext("2d")!;
  g.fillStyle = CREAM;
  g.fillRect(0, 0, size, size);
  g.fillStyle = "#1b1b1e";
  if (key === "logo") {
    drawStack(g, size);
  } else {
    g.font = LEGEND_FONT.replace("1px", "560px");
    g.textAlign = "center";
    g.textBaseline = "middle";
    g.translate(size / 2, size / 2);
    g.scale(1.14, 1);
    g.fillText(key.toUpperCase(), 0, 28);
  }
  const texture = new CanvasTexture(canvas);
  texture.colorSpace = SRGBColorSpace;
  texture.anisotropy = 8;
  return texture;
}

/** Draws the symbol of the real key: a tray with sheets above it. */
function drawStack(g: CanvasRenderingContext2D, size: number): void {
  g.save();
  g.translate(size / 2 - 40, size / 2 + 215);
  g.strokeStyle = "#a3968f";
  g.lineWidth = 34;
  g.lineJoin = "miter";
  g.beginPath();
  g.moveTo(-190, -150);
  g.lineTo(-190, 0);
  g.lineTo(190, 0);
  g.lineTo(190, -150);
  g.stroke();
  g.fillStyle = "#e2512f";
  const sheets: [number, number, number][] = [
    [0, -95, 0], [4, -180, 0.1], [26, -268, 0.3], [78, -352, 0.56], [160, -418, 0.85],
  ];
  for (const [x, y, angle] of sheets) {
    g.save();
    g.translate(x, y);
    g.rotate(angle);
    g.fillRect(-118, -20, 236, 40);
    g.restore();
  }
  g.restore();
}

/** PBT plastic. It is matte, has a fine grain and lets some light through. */
function plastic(light: Color, glow: Color, map?: CanvasTexture): MeshPhysicalMaterial {
  const material = new MeshPhysicalMaterial({
    color: map ? "#ffffff" : CREAM,
    map: map ?? null,
    roughness: 0.62,
    specularIntensity: 0.6,
    sheen: 0.2,
    sheenRoughness: 0.5,
  });
  material.emissive = glow;
  material.onBeforeCompile = (shader) => {
    shader.uniforms.ledColor = { value: light };
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nvarying vec3 spot;\nvarying vec3 side;")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\nspot = position;\nside = normal;");
    shader.fragmentShader = shader.fragmentShader
      .replace(
        "#include <common>",
        `#include <common>
        varying vec3 spot;
        varying vec3 side;
        uniform vec3 ledColor;
        float hash(vec3 p) {
          p = fract(p * 0.3183099 + 0.1);
          p *= 17.0;
          return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
        }
        float noise(vec3 x) {
          vec3 i = floor(x), f = fract(x);
          f = f * f * (3.0 - 2.0 * f);
          return mix(
            mix(mix(hash(i), hash(i + vec3(1, 0, 0)), f.x), mix(hash(i + vec3(0, 1, 0)), hash(i + vec3(1, 1, 0)), f.x), f.y),
            mix(mix(hash(i + vec3(0, 0, 1)), hash(i + vec3(1, 0, 1)), f.x), mix(hash(i + vec3(0, 1, 1)), hash(i + vec3(1, 1, 1)), f.x), f.y),
            f.z);
        }`,
      )
      .replace(
        "#include <normal_fragment_maps>",
        `#include <normal_fragment_maps>
        vec3 g = spot * 85.0;
        // Remove the grain when it becomes smaller than a pixel.
        float fine = 1.0 - smoothstep(0.35, 0.9, length(fwidth(g)));
        if (fine > 0.0) {
          normal = normalize(normal + 0.16 * fine * (vec3(noise(g), noise(g + 31.7), noise(g + 67.1)) - 0.5));
        }`,
      )
      .replace(
        "#include <emissivemap_fragment>",
        `#include <emissivemap_fragment>
        float under = exp(-7.5 * spot.y) + 0.9 * step(side.y, -0.5);
        // The light is strongest between the caps and at the front, near the lamps.
        float reach = 0.35 + 0.65 * abs(side.x) + 0.35 * max(side.z, 0.0);
        totalEmissiveRadiance += diffuseColor.rgb * ledColor * under * reach * 0.6;`,
      );
  };
  return material;
}

export interface Keycap {
  group: Group;
  /** Color of the light in the cap. */
  glow: Color;
}

export function createKeycap(key: PadKey, parts: Parts, light: Color): Keycap {
  const uv = parts.face.clone();
  const position = uv.getAttribute("position");
  const at = new Float32Array(position.count * 2);
  for (let i = 0; i < position.count; i++) {
    at[i * 2] = position.getX(i) / (2 * FACE) + 0.5;
    at[i * 2 + 1] = 0.5 - position.getZ(i) / (2 * FACE);
  }
  uv.setAttribute("uv", new BufferAttribute(at, 2));

  const glow = new Color(0);
  const stem = new Mesh(parts.stem, new MeshPhysicalMaterial({ color: "#121316", roughness: 0.3 }));
  // The zero point of the stem is on the case. That of the cap is at its bottom.
  stem.position.y = -SWITCH;
  const group = new Group();
  group.add(new Mesh(parts.cap, plastic(light, glow)), new Mesh(uv, plastic(light, glow, legend(key))), stem);
  for (const mesh of group.children) mesh.castShadow = mesh.receiveShadow = true;
  return { group, glow };
}
