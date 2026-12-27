import {
  CatmullRomCurve3, Curve, CylinderGeometry, Float32BufferAttribute, Group, Mesh, MeshDepthMaterial,
  MeshPhysicalMaterial, MeshStandardMaterial, Plane, Ray, RGBADepthPacking, TubeGeometry, Vector3,
  type BufferGeometry, type Material,
} from "three";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";
import { Plug } from "./plug";
import { NODES, Rope } from "./rope";

const TURNS = 62;
const COIL_RADIUS = 0.19;
const RINGS = 2600;
const SIDES = 10;
/** The start of the wire, behind the plug. */
const START = -0.4;
/** The user can hold only the part of the path that is near the pad. */
const HOLD = { from: 0.004, to: 0.62, step: 0.004 };
/** A hold before this place on the path holds the plug. */
const PLUG_END = 0.07;

/** The path of the cable from the port, without the coil. */
const PATH = new CatmullRomCurve3([
  new Vector3(0, 0, 0),
  new Vector3(0, 0, -0.8),
  new Vector3(0.08, 0.02, -1.5),
  new Vector3(0.7, 0.12, -2.6),
  new Vector3(0.6, 0.3, -3.7),
  new Vector3(-1, 0.6, -4.4),
  new Vector3(-4, 0.9, -4.7),
  new Vector3(-8, 2, -6),
  new Vector3(-14, 5, -11),
]);

/**
 * Gives the place on the path for a place on the wire. The coil gets most of the
 * wire, but it uses only a short part of the path.
 */
function alongPath(t: number): number {
  if (t < 0.06) return (t / 0.06) * 0.14;
  if (t > 0.94) return Math.min(0.5 + (t - 0.94) * (0.5 / 0.06), 1);
  return 0.14 + ((t - 0.06) / 0.88) * 0.36;
}

/** Makes a coil from the middle part of the path. The ends stay straight. */
class Coil extends Curve<Vector3> {
  readonly #frames = PATH.computeFrenetFrames(600);

  override getPoint(t: number, target = new Vector3()): Vector3 {
    const along = alongPath(t);
    PATH.getPointAt(along, target);
    const wound = Math.min(Math.max((t - 0.06) / 0.012, 0), Math.max((0.94 - t) / 0.012, 0), 1);
    if (wound === 0) return target;
    const radius = COIL_RADIUS * wound * wound * (3 - 2 * wound);
    const frame = Math.round(along * 600);
    const angle = ((t - 0.06) / 0.88) * TURNS * Math.PI * 2;
    return target
      .addScaledVector(this.#frames.normals[frame]!, Math.cos(angle) * radius)
      .addScaledVector(this.#frames.binormals[frame]!, Math.sin(angle) * radius);
  }
}

/**
 * Bends the wire in the shader. A vertex moves with its point on the path, and
 * turns with the path around that point. Thus the coil stays round.
 */
const BEND = /* glsl */ `
  uniform vec3 nodes[${NODES}];
  attribute vec3 pathPoint;
  attribute vec3 pathTangent;
  attribute float pathPlace;
  vec3 bendShift;
  vec3 bendAxis;
  float bendCos;
  void prepareBend() {
    float place = pathPlace * ${(NODES - 3).toFixed(1)};
    int first = int(min(floor(place), ${(NODES - 4).toFixed(1)}));
    float t = place - float(first);
    float s = 1.0 - t;
    vec3 a = nodes[first], b = nodes[first + 1], c = nodes[first + 2], d = nodes[first + 3];
    bendShift = (s * s * s * a + (3.0 * t * t * t - 6.0 * t * t + 4.0) * b
      + (3.0 * s * s * s - 6.0 * s * s + 4.0) * c + t * t * t * d) / 6.0;
    vec3 slope = 0.5 * (-s * s * a + (3.0 * t * t - 4.0 * t) * b
      + (-3.0 * t * t + 2.0 * t + 1.0) * c + t * t * d) * ${((NODES - 3) / PATH.getLength()).toFixed(5)};
    vec3 direction = normalize(pathTangent + slope);
    bendAxis = cross(pathTangent, direction);
    bendCos = dot(pathTangent, direction);
  }
  vec3 turn(vec3 v) {
    vec3 side = cross(bendAxis, v);
    return v + side + cross(bendAxis, side) / max(1.0 + bendCos, 0.05);
  }`;

function bendable<T extends Material>(material: T, nodes: Vector3[]): T {
  material.onBeforeCompile = (shader) => {
    shader.uniforms.nodes = { value: nodes };
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", `#include <common>\n${BEND}`)
      .replace("void main() {", "void main() {\nprepareBend();")
      .replace("#include <beginnormal_vertex>", "vec3 objectNormal = turn(normal);")
      .replace("#include <begin_vertex>", "vec3 transformed = pathPoint + bendShift + turn(position - pathPoint);");
  };
  return material;
}

/** Makes the wire and gives each vertex its place on the path. */
function wire(): BufferGeometry {
  const coil = new Coil();
  const geometry = new TubeGeometry(coil, RINGS, 0.052, SIDES);
  const points: number[] = [];
  const tangents: number[] = [];
  const places: number[] = [];
  for (let ring = 0; ring <= RINGS; ring++) {
    const along = alongPath(coil.getUtoTmapping(ring / RINGS));
    const point = PATH.getPointAt(along);
    const tangent = PATH.getTangentAt(along);
    for (let side = 0; side <= SIDES; side++) {
      points.push(point.x, point.y, point.z);
      tangents.push(tangent.x, tangent.y, tangent.z);
      places.push(along);
    }
  }
  geometry.setAttribute("pathPoint", new Float32BufferAttribute(points, 3));
  geometry.setAttribute("pathTangent", new Float32BufferAttribute(tangents, 3));
  geometry.setAttribute("pathPlace", new Float32BufferAttribute(places, 1));
  return geometry;
}

/** A place where the user can hold the cable. */
export interface Hold {
  /** The place on the path, from 0 to 1. */
  along: number;
  /** The user holds the plug, not the cable. */
  plug: boolean;
  /** The point that the user holds, in world coordinates. */
  point: Vector3;
}

export interface Cable {
  group: Group;
  plug: Plug;
  /** Finds the part of the cable that a ray in world coordinates touches. */
  find(ray: Ray): Hold | null;
  /** Holds a part of the cable that `find` gave. */
  grab(hold: Hold): void;
  /** Pulls the held part to a ray. It moves on a plane with the given normal. */
  pull(ray: Ray, normal: Vector3): void;
  release(): void;
  step(dt: number, damping?: number): void;
}

/**
 * Makes the coiled USB-C cable. The zero point of the group is the port.
 * `changed` tells if the cable is connected.
 */
export function createCable(color: string, changed: (connected: boolean) => void): Cable {
  const sleeve = new MeshPhysicalMaterial({ color, roughness: 0.55, clearcoat: 0.2, clearcoatRoughness: 0.5 });
  const group = new Group();
  const plugParts = new Group();
  group.add(plugParts);
  const metal = new MeshStandardMaterial({ color: "#c3c8cc", metalness: 1, roughness: 0.28 });
  const add = (geometry: BufferGeometry, material: Material, z: number) => {
    const mesh = new Mesh(geometry, material);
    mesh.position.z = z;
    mesh.castShadow = mesh.receiveShadow = true;
    // The function `find` finds the plug.
    mesh.raycast = () => {};
    plugParts.add(mesh);
  };
  add(new RoundedBoxGeometry(0.42, 0.135, 0.3, 5, 0.06), metal, 0.05);
  add(new RoundedBoxGeometry(0.56, 0.3, 0.72, 6, 0.07), sleeve, -0.42);
  // The strain relief: a sleeve with ribs that becomes thinner.
  for (let i = 0; i < 6; i++) {
    add(new CylinderGeometry(0.105 - i * 0.008, 0.108 - i * 0.008, 0.04, 24).rotateX(Math.PI / 2), sleeve, -0.8 - i * 0.056);
  }
  add(new CylinderGeometry(0.06, 0.082, 0.36, 24).rotateX(Math.PI / 2).rotateY(Math.PI), sleeve, -0.94);

  const rope = new Rope();
  const line = new Mesh(wire(), bendable(sleeve.clone(), rope.nodes));
  line.customDepthMaterial = bendable(new MeshDepthMaterial({ depthPacking: RGBADepthPacking }), rope.nodes);
  line.position.z = START;
  line.castShadow = line.receiveShadow = true;
  // The shader moves the wire. Thus three.js cannot know its position.
  line.frustumCulled = false;
  line.raycast = () => {};
  group.add(line);

  const points: { along: number; rest: Vector3 }[] = [];
  for (let along = HOLD.from; along <= HOLD.to; along += HOLD.step) {
    points.push({ along, rest: PATH.getPointAt(along) });
  }
  const plug = new Plug(changed);
  const now = new Vector3();
  const plane = new Plane();
  let held: Hold | null = null;
  /** The position of the held point while the plug is in the port. */
  const home = new Vector3();
  const touch = new Vector3();
  return {
    group,
    plug,
    find(ray) {
      let best: Hold | null = null;
      let nearest = COIL_RADIUS + 0.06;
      for (const { along, rest } of points) {
        line.localToWorld(rope.offset(along, now).add(rest));
        const miss = ray.distanceToPoint(now);
        if (miss >= nearest) continue;
        nearest = miss;
        best = { along, plug: along < PLUG_END, point: now.clone() };
      }
      return best;
    },
    grab(hold) {
      held = hold;
      PATH.getPointAt(hold.along, home);
      if (!hold.plug) rope.grab(hold.along);
    },
    pull(ray, normal) {
      if (!held) return;
      // The plug moves on a plane through the port. Thus the user can find the port again.
      line.localToWorld(now.copy(home));
      const miss = ray.distanceToPoint(now);
      plane.setFromNormalAndCoplanarPoint(normal, held.plug ? now : held.point);
      const point = ray.intersectPlane(plane, touch);
      if (!point) return;
      const offset = line.worldToLocal(point).sub(home);
      if (held.plug) {
        plug.pull(offset, miss);
        return;
      }
      // Keep the cable behind the case.
      offset.z = Math.min(offset.z, -0.3 - home.z);
      rope.pull(offset);
    },
    release() {
      if (held?.plug) plug.release();
      held = null;
      rope.release();
    },
    step(dt, damping) {
      plug.step(dt);
      plugParts.position.copy(plug.offset);
      rope.start.copy(plug.offset);
      rope.step(dt, damping);
    },
  };
}
