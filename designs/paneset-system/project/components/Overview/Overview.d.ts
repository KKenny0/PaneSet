import type { WindowItem, Preferences, SelectionState } from "../src/model";

export interface OverviewProps {
  items?: WindowItem[];
  selected?: WindowItem['id'][];
  settings?: Preferences;
  display?: number;
  layout?: 0 | 1 | 2 | 3;
  live?: boolean;
  stage?: boolean;
  onAction?: (action: "arrange" | "stage" | "settings" | "close" | "undo" | "refresh", selection?: SelectionState) => void;
}

export declare function Overview(props?: OverviewProps): HTMLElement;
