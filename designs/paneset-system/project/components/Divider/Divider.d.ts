export interface DividerProps {
  value?: number;
  min?: number;
  max?: number;
  onChange?: (ratio: number) => void;
}

export declare function Divider(props?: DividerProps): HTMLElement;
