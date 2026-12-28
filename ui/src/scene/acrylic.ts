import { MeshPhysicalMaterial, Vector3, type Color } from "three";

// These sizes come from photos of a V2. One unit is the distance between two keys.
export const WIDTH = 3.62;
export const DEPTH = 1.8;
export const HEIGHT = 0.72;

/** Opening for the USB plug in the back wall: center x, half of the width, top. */
export const NOTCH = { x: 1.1, half: 0.29, top: -0.33 };

/**
 * The lights from left to right: one in front of each switch and one at each end. The
 * keyboard tells its colors in the same sequence.
 */
export const LEDS = [
  new Vector3(-1.5, -0.45, -0.1),
  new Vector3(-1, -0.2, 0.27),
  new Vector3(0, -0.2, 0.27),
  new Vector3(1, -0.2, 0.27),
  new Vector3(1.5, -0.45, -0.1),
];

/**
 * Follows a ray from the surface into the case and adds the light on its path.
 * The walls are white acrylic. The circuit board and the switches are in the
 * empty space between the walls. Deep parts are less sharp than parts near the
 * surface, because the surface is frosted.
 */
const MARCH = /* glsl */ `
  varying vec3 inside;
  varying vec3 eye;
  varying vec3 outward;
  uniform vec3 ledPosition[${LEDS.length}];
  uniform vec3 ledColor[${LEDS.length}];

  const vec3 HALF = vec3(${WIDTH / 2}, ${HEIGHT / 2}, ${DEPTH / 2});
  const int STEPS = 26;

  float box(vec3 p, vec3 b) {
    vec3 q = abs(p) - b;
    return length(max(q, 0.0)) + min(max(q.x, max(q.y, q.z)), 0.0);
  }
  float solid(float d, float soft) { return 1.0 - smoothstep(-soft, soft, d); }

  vec3 throughAcrylic() {
    vec3 middle = vec3(0.0, -HALF.y, 0.0);
    vec3 p = inside - middle;
    vec3 view = normalize(inside - eye);
    vec3 ray = refract(view, normalize(outward), 1.0 / 1.49);
    vec3 far = (sign(ray) * HALF - p) / (ray + vec3(1e-5));
    float path = clamp(min(far.x, min(far.y, far.z)), 0.0, 3.0);
    float stride = path / float(STEPS);
    // Noise hides the steps. It also looks like the grain of the surface.
    float grain = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));

    vec3 seen = vec3(0.0);
    float clear = 1.0;
    for (int i = 0; i < STEPS; i++) {
      float s = (float(i) + grain) * stride;
      vec3 q = p + ray * s;
      vec3 at = q + middle;
      float soft = max(0.012 + 0.2 * s, stride);

      float hollow = solid(box(q - vec3(0.0, -0.02, 0.0), HALF - vec3(0.13, 0.11, 0.13)), soft * 0.6);
      vec2 corner = abs(q.xz) - (HALF.xz - 0.2);
      hollow *= 1.0 - solid(length(corner) - 0.12, soft);
      float board = solid(box(at - vec3(0.0, -0.4, 0.0), vec3(1.6, 0.035, 0.7)), soft);
      float nearest = at.x - clamp(floor(at.x + 0.5), -1.0, 1.0);
      float body = solid(box(vec3(nearest, at.y + 0.2, at.z), vec3(0.33, 0.16, 0.33)), soft);

      // Daylight decreases with the depth. It is brightest at the edges.
      vec3 rim = HALF - abs(q);
      float edge = exp(-16.0 * (rim.x + rim.y + rim.z - max(rim.x, max(rim.y, rim.z))));
      float day = 0.03 + 0.07 * exp(-6.0 * min(rim.x, min(rim.y, rim.z))) + 0.3 * edge;

      vec3 lamps = vec3(0.0);
      for (int j = 0; j < ${LEDS.length}; j++) {
        vec3 away = at - ledPosition[j];
        float d = dot(away, away) + 0.12 * soft * soft;
        float shade = j > 0 && j < ${LEDS.length - 1} && at.y < -0.42 ? 0.45 : 1.0;
        lamps += shade * (ledColor[j] * 0.36 / (0.07 + d * 1.6) + (0.3 + ledColor[j]) * 0.034 / (0.006 + d * (1.0 + 9.0 * d)));
      }
      lamps *= 1.0 + 2.2 * edge;

      float milk = mix(3.4, 0.55, hollow);
      float parts = 9.0 * max(board, body);
      vec3 tint = mix(vec3(0.86, 0.92, 0.95), mix(vec3(0.2, 0.22, 0.24), vec3(0.05, 0.075, 0.085), board), parts / (parts + milk));
      float taken = 1.0 - exp(-(milk + parts) * stride);
      seen += clear * taken * tint * (day + lamps);
      clear *= 1.0 - taken;
    }
    vec3 mean = vec3(0.0);
    for (int j = 0; j < ${LEDS.length}; j++) mean += ledColor[j] / float(${LEDS.length});
    return seen + clear * (vec3(0.05, 0.06, 0.07) + mean * 0.12);
  }`;

/** `lights` has the color of each light in `LEDS`. */
export function acrylic(lights: Color[]): MeshPhysicalMaterial {
  const material = new MeshPhysicalMaterial({
    color: "#262d31",
    roughness: 0.46,
    specularIntensity: 0.8,
  });
  material.onBeforeCompile = (shader) => {
    shader.uniforms.ledPosition = { value: LEDS };
    shader.uniforms.ledColor = { value: lights };
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nvarying vec3 inside;\nvarying vec3 eye;\nvarying vec3 outward;")
      .replace(
        "#include <begin_vertex>",
        `#include <begin_vertex>
        // This is correct only for meshes that do not turn in the case.
        inside = position;
        outward = normal;
        eye = (inverse(modelMatrix) * vec4(cameraPosition, 1.0)).xyz;`,
      );
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", `#include <common>\n${MARCH}`)
      .replace(
        "#include <clipping_planes_fragment>",
        `#include <clipping_planes_fragment>
        if (inside.z < ${-DEPTH / 2 + 0.05} && inside.y < ${NOTCH.top}
          && inside.y > ${-HEIGHT + 0.07} && abs(inside.x - ${NOTCH.x}) < ${NOTCH.half}) discard;`,
      )
      .replace(
        "#include <emissivemap_fragment>",
        "#include <emissivemap_fragment>\ntotalEmissiveRadiance += throughAcrylic();",
      );
    shader.fragmentShader = shader.fragmentShader.replace(
      "#include <opaque_fragment>",
      "outgoingLight = min(outgoingLight, vec3(2.0));\n#include <opaque_fragment>",
    );
  };
  return material;
}
