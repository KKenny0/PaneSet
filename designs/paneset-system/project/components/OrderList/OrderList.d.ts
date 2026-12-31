import type { WindowItem } from "../src/model";

export interface OrderListProps {
  items?: WindowItem[];
  onChange?: (items: WindowItem[], focusKey: string | null) => void;
}

export declare function OrderList(props?: OrderListProps): HTMLElement;
