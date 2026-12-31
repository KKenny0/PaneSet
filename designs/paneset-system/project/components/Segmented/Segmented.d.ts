import type { IconName } from "../src/model";

export interface SegmentedProps {
  label?: string;
  options?: string[];
  icons?: IconName[];
  value?: number;
  stack?: boolean;
  id?: string;
  onChange?: (index: number) => void;
}

export declare function Segmented(props?: SegmentedProps): HTMLElement;
