export interface PullHandleProps {
  joint: HTMLElement & {setProgress(v:number): void;
  animateTo(v:number): void};
  linked: boolean;
  axis?: 'x'|'y';
  label?: string;
  onChange?: (active:boolean)=>void
}
export declare function PullHandle(props: PullHandleProps): HTMLElement & {sync(active:boolean): void};
