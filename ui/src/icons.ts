/** The lines of each icon, in a square of 24 units. */
const ICONS = {
  /** An arrow that goes back in a circle. */
  reset: ["M4 4v5h5", "M4.6 9A8.2 8.2 0 1 1 3.8 13.5"],
  /** A light bulb. */
  light: ["M9 17.5c0-2.6-3-3.8-3-7.6a6 6 0 0 1 12 0c0 3.8-3 5-3 7.6z", "M10 21h4"],
  /** A speaker with sound waves. */
  soundOn: ["M4 9.5v5h3.5L12 18.5v-13L7.5 9.5z", "M15.5 9a4.2 4.2 0 0 1 0 6", "M18.2 6.3a8 8 0 0 1 0 11.4"],
  /** A speaker with a cross. */
  soundOff: ["M4 9.5v5h3.5L12 18.5v-13L7.5 9.5z", "M16 9.5l5 5", "M21 9.5l-5 5"],
  /** A globe. */
  language: [
    "M12 3.5a8.5 8.5 0 1 0 0 17a8.5 8.5 0 1 0 0-17z",
    "M3.5 12h17",
    "M12 3.5c5 4.8 5 12.2 0 17c-5-4.8-5-12.2 0-17z",
  ],
} as const;

export type IconName = keyof typeof ICONS;

const SVG = "http://www.w3.org/2000/svg";

/** Makes an icon. Screen readers ignore it. Thus its button must have a label. */
export function icon(name: IconName): SVGSVGElement {
  const svg = document.createElementNS(SVG, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  for (const lines of ICONS[name]) {
    const path = document.createElementNS(SVG, "path");
    path.setAttribute("d", lines);
    svg.append(path);
  }
  return svg;
}

/** Shows only an icon in a button. The label is its tooltip and its accessible name. */
export function setIcon(element: HTMLElement, name: IconName, label: string): void {
  element.classList.add("glyph");
  element.replaceChildren(icon(name));
  element.title = label;
  element.setAttribute("aria-label", label);
}
