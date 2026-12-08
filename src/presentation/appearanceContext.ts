import { createContext } from "react";
import {
  DEFAULT_APPEARANCE,
  type TerminalAppearance,
} from "../domain/appearance";

/** Terminal preferences shared with every embedded terminal. */
export const TerminalAppearanceContext = createContext<TerminalAppearance>(
  DEFAULT_APPEARANCE.terminal,
);
