import type { Preferences } from "../src/model";

export interface TrayMenuProps {
  settings?: Preferences;
  history?: string[];
  conflict?: boolean;
  onAction?: (action: "open" | "mru" | "screen" | "undo" | "settings" | "refresh" | "quit" | `restore${number}`) => void;
}

export declare function TrayMenu(props?: TrayMenuProps): HTMLElement;
