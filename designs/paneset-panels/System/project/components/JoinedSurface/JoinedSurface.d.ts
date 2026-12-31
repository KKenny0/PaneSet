export interface JoinedSurfaceProps {
  parts: Array<Node | string | (Node | string)[]>;
  axis?: 'x'|'y';
  joins?: Array<'child'|'pair'|'tight'|'apart'>;
  compact?: boolean;
  title?: string
}
export declare function JoinedSurface(props: JoinedSurfaceProps): HTMLElement & {joints: HTMLElement[];setAxis(axis:"x"|"y"): void; setLinked(active:boolean,slow?:boolean): void};
