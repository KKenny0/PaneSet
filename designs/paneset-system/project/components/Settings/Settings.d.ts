import type { Preferences } from "../src/model";

export interface SettingsProps {
  page?: 0 | 1 | 2 | 3 | 4 | 5;
  settings?: Preferences;
  onChange?: (settings: Preferences) => void;
  onClose?: () => void;
}

export declare function Settings(props?: SettingsProps): HTMLElement;
