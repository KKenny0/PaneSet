import type { WindowItem } from "../src/model";

export interface WindowTileProps {
  item?: WindowItem;
  order?: number;
  onClick?: (id: WindowItem['id']) => void;
  onKey?: (event: KeyboardEvent) => void;
}

export declare function WindowTile(props?: WindowTileProps): HTMLElement;
