export interface SegmentedProps {
  items: Array<string | [string,string]>;
  active?: number;
  title?: string;
  onChange?: (index:number)=>void
}
export declare function Segmented(props: SegmentedProps): HTMLElement;
