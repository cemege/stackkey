import { BackSide, BoxGeometry, Color, Mesh, MeshBasicMaterial, PlaneGeometry, Scene } from "three";

/**
 * Makes the room that the pad reflects. The room is dark and has large light
 * panels, as in a photo studio. The panels make clear reflections on the edges.
 */
export function createStudio(): Scene {
  const scene = new Scene();
  scene.add(new Mesh(new BoxGeometry(20, 20, 20), new MeshBasicMaterial({ color: "#1a2228", side: BackSide })));
  const panel = (color: string, power: number, w: number, h: number, x: number, y: number, z: number) => {
    const mesh = new Mesh(
      new PlaneGeometry(w, h),
      new MeshBasicMaterial({ color: new Color(color).multiplyScalar(power) }),
    );
    mesh.position.set(x, y, z);
    mesh.lookAt(0, 0, 0);
    scene.add(mesh);
  };
  panel("#fff4e4", 7, 9, 5, -3, 9, 2);
  panel("#eaf4ff", 5, 2.5, 11, -9, 2, 3);
  panel("#cfe6ff", 7, 1.6, 10, 9, 2, -3);
  panel("#ffffff", 3.2, 13, 4, -1, 1, 9.5);
  panel("#cfdcec", 1.8, 14, 6, 2, -9, 1);
  return scene;
}
