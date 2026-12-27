import {
  AdditiveBlending, BackSide, BufferGeometry, DataTexture, Float32BufferAttribute,
  Group, LinearFilter, Mesh, MeshBasicMaterial, Points, RepeatWrapping, ShaderMaterial,
  SphereGeometry, SRGBColorSpace,
} from "three";

/** Makes the same random numbers at each start. Thus the sky does not change. */
function random(seed: number): () => number {
  let s = seed;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 2 ** 32;
  };
}

/** Makes smooth noise that repeats in x. Thus there is no line in the sky. */
function noise(rand: () => number): (x: number, y: number, period: number) => number {
  const table = Float32Array.from({ length: 65536 }, rand);
  const at = (x: number, y: number) => table[((y & 255) << 8) | (x & 255)]!;
  const ease = (t: number) => t * t * (3 - 2 * t);
  return (x, y, period) => {
    const x0 = Math.floor(x);
    const y0 = Math.floor(y);
    const fx = ease(x - x0);
    const fy = ease(y - y0);
    const a = x0 % period;
    const b = (x0 + 1) % period;
    const top = at(a, y0) * (1 - fx) + at(b, y0) * fx;
    const bottom = at(a, y0 + 1) * (1 - fx) + at(b, y0 + 1) * fx;
    return top * (1 - fy) + bottom * fy;
  };
}

function nebula(): DataTexture {
  const width = 768;
  const height = 384;
  const value = noise(random(7));
  const data = new Uint8Array(width * height * 4);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const layer = (offset: number) => {
        let sum = 0;
        let weight = 0.5;
        let period = 4;
        for (let o = 0; o < 5; o++, weight /= 2, period *= 2) {
          sum += weight * value((x / width) * period, (y / width) * period + offset, period);
        }
        return sum;
      };
      const haze = Math.max(0, layer(0) - 0.42) * 2.4;
      const ember = Math.max(0, layer(40) - 0.52) * 2.6;
      const i = (y * width + x) * 4;
      data[i] = 7 + haze * 16 + ember * 92;
      data[i + 1] = 11 + haze * 52 + ember * 40;
      data[i + 2] = 19 + haze * 70 + ember * 22;
      data[i + 3] = 255;
    }
  }
  const texture = new DataTexture(data, width, height);
  texture.colorSpace = SRGBColorSpace;
  texture.wrapS = RepeatWrapping;
  texture.magFilter = texture.minFilter = LinearFilter;
  texture.needsUpdate = true;
  return texture;
}

const STAR_VERTEX = /* glsl */ `
  attribute float size;
  attribute float phase;
  uniform float time;
  uniform float ratio;
  varying float glow;
  void main() {
    glow = 0.7 + 0.3 * sin(time * 0.9 + phase);
    vec4 view = modelViewMatrix * vec4(position, 1.0);
    gl_PointSize = size * ratio;
    gl_Position = projectionMatrix * view;
  }`;

const STAR_FRAGMENT = /* glsl */ `
  varying float glow;
  void main() {
    float d = length(gl_PointCoord - 0.5) * 2.0;
    float light = pow(max(0.0, 1.0 - d), 2.2) * glow;
    gl_FragColor = vec4(vec3(0.92, 0.96, 1.0) * light, light);
  }`;

export interface Space {
  group: Group;
  update(time: number): void;
}

export function createSpace(pixelRatio: number): Space {
  const group = new Group();
  group.add(
    new Mesh(
      new SphereGeometry(60, 48, 32),
      new MeshBasicMaterial({ map: nebula(), side: BackSide, depthWrite: false }),
    ),
  );

  const rand = random(42);
  const position: number[] = [];
  const size: number[] = [];
  const phase: number[] = [];
  for (let i = 0; i < 1700; i++) {
    const y = rand() * 2 - 1;
    const a = rand() * Math.PI * 2;
    const r = Math.sqrt(1 - y * y) * 50;
    position.push(Math.cos(a) * r, y * 50, Math.sin(a) * r);
    size.push(1.4 + rand() ** 9 * 7);
    phase.push(rand() * 40);
  }
  const geometry = new BufferGeometry();
  geometry.setAttribute("position", new Float32BufferAttribute(position, 3));
  geometry.setAttribute("size", new Float32BufferAttribute(size, 1));
  geometry.setAttribute("phase", new Float32BufferAttribute(phase, 1));
  const stars = new ShaderMaterial({
    vertexShader: STAR_VERTEX,
    fragmentShader: STAR_FRAGMENT,
    uniforms: { time: { value: 0 }, ratio: { value: pixelRatio } },
    transparent: true,
    depthWrite: false,
    blending: AdditiveBlending,
  });
  group.add(new Points(geometry, stars));

  return {
    group,
    update(time) {
      stars.uniforms.time!.value = time;
      group.rotation.y = time * 0.004;
    },
  };
}
