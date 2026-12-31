export interface ReferencePanelProps {
  linked?: boolean;
  onChange?: (linked:boolean,alternate:boolean,swap:boolean)=>void
}
export declare function ReferencePanel(props: ReferencePanelProps): HTMLElement & {setRelation(v:boolean, notify?:boolean, animate?:boolean, slow?:boolean):void; swap():void};
