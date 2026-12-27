import type { BufferGeometry, Mesh } from "three";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import file from "../assets/parts.glb?url";

/** Switch and keycap meshes, see `assets/README.md` for where they come from. */
export type Parts = Record<"housing" | "base" | "stem" | "cap" | "face", BufferGeometry>;

export async function loadParts(): Promise<Parts> {
  const { scene } = await new GLTFLoader().loadAsync(file);
  const geometry = (name: string) => (scene.getObjectByName(name) as Mesh).geometry;
  return {
    housing: geometry("housing"),
    base: geometry("base"),
    stem: geometry("stem"),
    cap: geometry("cap"),
    face: geometry("face"),
  };
}
