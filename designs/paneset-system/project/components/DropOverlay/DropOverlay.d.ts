import type { Modifier } from "../src/model";

export interface DropOverlayProps {
  required?: Modifier[];
  held?: Modifier[];
  value?: 0 | 1;
  onChange?: (side: number) => void;
}

export declare function DropOverlay(props?: DropOverlayProps): HTMLElement;
