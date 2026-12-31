export interface OverviewProps {
  initial?: number[];
  group?: boolean;
  shortcuts?: [string,string,string,string,string];
  onApply?: (state:object)=>void
}
export declare function Overview(props: OverviewProps): HTMLElement;
