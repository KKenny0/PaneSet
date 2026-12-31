export interface RelationPairProps {
  state?: 'apart'|'selected'|'linked';
  axis?: 'x'|'y';
  names?: [string,string];
  onChange?: (state:string)=>void
}
export declare function RelationPair(props: RelationPairProps): HTMLElement & {setState(state:"apart"|"selected"|"linked", animate?: boolean, slow?: boolean): void};
