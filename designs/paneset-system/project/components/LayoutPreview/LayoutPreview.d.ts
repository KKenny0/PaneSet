import type { WindowItem } from "../src/model";

export interface LayoutPreviewProps {
  count?: number;
  layout?: 0 | 1 | 2 | 3;
  display?: number;
  items?: WindowItem[];
}

export declare function LayoutPreview(props?: LayoutPreviewProps): HTMLElement;
