import {
  CatmullRomCurve3, Curve, CylinderGeometry, Group, Mesh, MeshPhysicalMaterial, MeshStandardMaterial,
  TubeGeometry, Vector3, type BufferGeometry, type Material,
} from "three";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";

const TURNS = 62;
const COIL_RADIUS = 0.19;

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

/** Makes a coil from the middle part of the path. The ends stay straight. */
class Coil extends Curve<Vector3> {
  readonly #frames = PATH.computeFrenetFrames(600);

  override getPoint(t: number, target = new Vector3()): Vector3 {
    // The coil gets most of the samples, but it uses only a short part of the path.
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

/** Makes the coiled USB-C cable. The zero point of the group is the port. */
export function createCable(color: string): Group {
  const sleeve = new MeshPhysicalMaterial({ color, roughness: 0.55, clearcoat: 0.2, clearcoatRoughness: 0.5 });
  const group = new Group();
  const metal = new MeshStandardMaterial({ color: "#c3c8cc", metalness: 1, roughness: 0.28 });
  const add = (geometry: BufferGeometry, material: Material, z: number) => {
    const mesh = new Mesh(geometry, material);
    mesh.position.z = z;
    mesh.castShadow = mesh.receiveShadow = true;
    group.add(mesh);
  };
  add(new RoundedBoxGeometry(0.42, 0.135, 0.3, 5, 0.06), metal, 0.05);
  add(new RoundedBoxGeometry(0.56, 0.3, 0.72, 6, 0.07), sleeve, -0.42);
  // The strain relief: a sleeve with ribs that becomes thinner.
  for (let i = 0; i < 6; i++) {
    add(new CylinderGeometry(0.105 - i * 0.008, 0.108 - i * 0.008, 0.04, 24).rotateX(Math.PI / 2), sleeve, -0.8 - i * 0.056);
  }
  add(new CylinderGeometry(0.06, 0.082, 0.36, 24).rotateX(Math.PI / 2).rotateY(Math.PI), sleeve, -0.94);
  add(new TubeGeometry(new Coil(), 2600, 0.052, 10), sleeve, -0.4);
  return group;
}
