export interface StageBarProps {
  state?: 'off'|'clear'|'live'|'paused';
  count?: number;
  onAction?: (state:string)=>void
}
export declare function StageBar(props: StageBarProps): HTMLElement;
