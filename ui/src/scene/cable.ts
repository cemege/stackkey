import { CatmullRomCurve3, Curve, Group, Mesh, MeshPhysicalMaterial, TubeGeometry, Vector3 } from "three";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";

const TURNS = 62;
const COIL_RADIUS = 0.19;

/** The path the cable takes away from the port, before it is coiled. */
const PATH = new CatmullRomCurve3([
  new Vector3(0, 0, 0),
  new Vector3(0, 0, -0.6),
  new Vector3(0.1, 0.02, -1.3),
  new Vector3(0.75, 0.15, -2.4),
  new Vector3(0.55, 0.4, -3.6),
  new Vector3(-1, 0.6, -4.4),
  new Vector3(-4, 0.9, -4.7),
  new Vector3(-8, 2, -6),
  new Vector3(-14, 5, -11),
]);

/** Winds the middle part of the path into a coil with straight ends. */
class Coil extends Curve<Vector3> {
  readonly #frames = PATH.computeFrenetFrames(600);

  override getPoint(t: number, target = new Vector3()): Vector3 {
    // The coil takes most of the samples but only a short piece of the path.
    const along = t < 0.06 ? (t / 0.06) * 0.14 : t > 0.94 ? 0.5 + (t - 0.94) * (0.5 / 0.06) : 0.14 + ((t - 0.06) / 0.88) * 0.36;
    PATH.getPointAt(Math.min(along, 1), target);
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

/** Coiled USB-C cable; the group's origin is the port. */
export function createCable(color: string): Group {
  const sleeve = new MeshPhysicalMaterial({ color, roughness: 0.55, clearcoat: 0.2, clearcoatRoughness: 0.5 });
  const group = new Group();
  const plug = new Mesh(new RoundedBoxGeometry(0.44, 0.24, 0.66, 5, 0.09), sleeve);
  plug.position.z = -0.34;
  const cord = new Mesh(new TubeGeometry(new Coil(), 2600, 0.052, 8), sleeve);
  cord.position.z = -0.4;
  group.add(plug, cord);
  return group;
}
