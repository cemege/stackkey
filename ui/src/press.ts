import type { PadKey } from "./types";

interface Model {
  press(key: PadKey, down: boolean): void;
}

interface Sound {
  down(): void;
  up(): void;
}

/** Moves a key of the model down or up. */
type Press = (key: PadKey, down: boolean) => void;

/** Connects the two sources of a key press to the model and its sound. */
export function connectPresses(model: Model, sound: Sound): { screen: Press; keyboard: Press } {
  return {
    /** The user clicks in the window. */
    screen: (key, down) => {
      model.press(key, down);
      if (down) sound.down();
      else sound.up();
    },
    /** The user presses the real keyboard. It makes its own sound, thus the app stays silent. */
    keyboard: (key, down) => model.press(key, down),
  };
}
