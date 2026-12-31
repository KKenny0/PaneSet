export interface OutputViewProps {
  ids: number[];
  state: 'off'|'clear'|'live'|'paused'
}
export declare function OutputView(props: OutputViewProps): HTMLElement;
