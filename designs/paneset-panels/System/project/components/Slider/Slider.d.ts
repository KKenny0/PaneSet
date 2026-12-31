export interface SliderProps {
  label: string;
  value: number;
  min?: number;
  max?: number;
  step?: number;
  onChange?: (value:number)=>void
}
export declare function Slider(props: SliderProps): HTMLElement;
