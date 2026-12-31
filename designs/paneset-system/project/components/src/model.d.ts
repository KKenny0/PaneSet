export type IconName = "search" | "settings" | "x" | "monitor" | "wand-sparkles" | "columns-2" | "columns-3" | "panels-top-left" | "layout-grid" | "panels-left-bottom" | "panel-left" | "rows-2" | "arrow-right-left" | "arrow-down-up" | "chevron-down" | "chevron-up" | "chevron-right" | "grip-vertical" | "undo-2" | "corner-down-left" | "keyboard" | "layers" | "palette" | "info" | "power" | "check" | "sun" | "moon" | "app-window" | "minimize-2" | "minus" | "refresh-cw" | "circle-check" | "image-off" | "mouse-pointer-2" | "rotate-ccw" | "list-restart" | "move-horizontal" | "copy" | "folder-open";
export type Modifier = "Ctrl" | "Alt" | "Shift" | "Win";

export interface WindowItem {
  id: string | number;
  title: string;
  app: string;
  label?: string;
  display?: number;
  thumbnail?: 0 | 1 | 2 | 3 | 4 | 5;
  icon?: string;
  src?: string;
  minimized?: boolean;
  reason?: string;
}

export interface Preferences {
  theme: 0 | 1 | 2;
  live: boolean;
  gap: 0 | 6 | 12 | 16;
  drag: boolean;
  modifiers: Modifier[];
  layout: 0 | 1 | 2 | 3;
  transparency: number;
  keys: string[];
  enabled: boolean[];
  startup: boolean;
}

export interface SelectionState {
  items: WindowItem[];
  order: WindowItem['id'][];
  layout: 0 | 1 | 2 | 3;
  display: number;
  live: boolean;
}
