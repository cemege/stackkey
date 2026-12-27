import {
  BufferGeometry, CanvasTexture, Float32BufferAttribute, Group, Mesh,
  MeshPhysicalMaterial, SRGBColorSpace,
} from "three";
import type { PadKey } from "../types";

// One unit is one key pitch, 19.05 mm.
const BASE = 0.47;
const TOP = 0.375;
const HEIGHT = 0.46;
const DISH = 0.035;
const AROUND = 96;
const DISH_RINGS = 14;

/** Point on a rounded square, `t` from 0 to 1 around it. */
function outline(t: number, half: number, corner: number): [number, number] {
  const a = t * Math.PI * 2;
  const c = Math.cos(a);
  const s = Math.sin(a);
  const n = corner;
  const r = half / (Math.abs(c) ** n + Math.abs(s) ** n) ** (1 / n);
  return [c * r, s * r];
}

interface Ring {
  half: number;
  corner: number;
  y: number;
}

/** Walls of an XDA cap: wide foot, soft shoulder, uniform on all sides. */
const WALL: Ring[] = [
  { half: BASE - 0.012, corner: 9, y: 0 },
  { half: BASE, corner: 9, y: 0.012 },
  { half: BASE - 0.004, corner: 8.5, y: 0.1 },
  { half: BASE - 0.022, corner: 7.5, y: 0.22 },
  { half: BASE - 0.045, corner: 6.6, y: 0.33 },
  { half: BASE - 0.062, corner: 6, y: 0.395 },
  { half: BASE - 0.075, corner: 5.6, y: 0.428 },
  { half: TOP + 0.005, corner: 5.2, y: HEIGHT - 0.012 },
  { half: TOP - 0.012, corner: 5, y: HEIGHT - 0.002 },
];

const dishHeight = (f: number) => HEIGHT - DISH * (1 - f * f);

function capGeometry(rings: Ring[], close: boolean): BufferGeometry {
  const position: number[] = [];
  const uv: number[] = [];
  const index: number[] = [];
  for (const ring of rings) {
    for (let i = 0; i <= AROUND; i++) {
      const [x, z] = outline(i / AROUND, ring.half, ring.corner);
      position.push(x, ring.y, z);
      uv.push(x / (2 * TOP) + 0.5, 0.5 - z / (2 * TOP));
    }
  }
  const row = AROUND + 1;
  for (let r = 0; r < rings.length - 1; r++) {
    for (let i = 0; i < AROUND; i++) {
      const a = r * row + i;
      index.push(a, a + row, a + 1, a + 1, a + row, a + row + 1);
    }
  }
  if (close) {
    const centre = position.length / 3;
    position.push(0, dishHeight(0), 0);
    uv.push(0.5, 0.5);
    const last = (rings.length - 1) * row;
    for (let i = 0; i < AROUND; i++) index.push(last + i, centre, last + i + 1);
  }
  const geometry = new BufferGeometry();
  geometry.setAttribute("position", new Float32BufferAttribute(position, 3));
  geometry.setAttribute("uv", new Float32BufferAttribute(uv, 2));
  geometry.setIndex(index);
  geometry.computeVertexNormals();
  return geometry;
}

const dishRings = (lift: number, from: number): Ring[] =>
  Array.from({ length: DISH_RINGS }, (_, i) => {
    const f = from * (1 - i / DISH_RINGS);
    return {
      half: (TOP - 0.012) * f,
      corner: 2 + 3 * f,
      y: dishHeight(f) + lift - (f === 1 ? 0.002 : 0),
    };
  });

const body = capGeometry([...WALL, ...dishRings(0, 1).slice(1)], true);
const face = capGeometry(dishRings(0.0015, 0.93), true);

/** Has to be loaded before a legend is painted. */
export const LEGEND_FONT = "700 1px 'Figtree Variable'";

function legend(key: PadKey): CanvasTexture {
  const size = 1024;
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = size;
  const g = canvas.getContext("2d")!;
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

/** A tray with a fanned stack of sheets, as on the real key. */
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

export interface Keycap {
  group: Group;
  hit: Mesh;
  material: MeshPhysicalMaterial;
}

export function createKeycap(key: PadKey): Keycap {
  const material = new MeshPhysicalMaterial({
    color: "#e9dfc4",
    roughness: 0.66,
    sheen: 0.25,
    sheenRoughness: 0.6,
    emissive: "#000000",
  });
  const hit = new Mesh(body, material);
  hit.userData.key = key;
  const print = new Mesh(
    face,
    new MeshPhysicalMaterial({
      map: legend(key),
      transparent: true,
      roughness: 0.66,
      polygonOffset: true,
      polygonOffsetFactor: -2,
    }),
  );
  const group = new Group();
  group.add(hit, print);
  return { group, hit, material };
}
