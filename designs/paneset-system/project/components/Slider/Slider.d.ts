export interface SliderProps {
  label?: string;
  value?: number;
  onPreview?: (percent: number) => void;
  onChange?: (percent: number) => void;
}

export declare function Slider(props?: SliderProps): HTMLElement;
