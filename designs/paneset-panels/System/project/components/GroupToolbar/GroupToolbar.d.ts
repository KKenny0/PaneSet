export interface GroupToolbarProps {
  linked?: boolean;
  ratio?: number;
  onLink?: (value:boolean)=>void;
  onSwap?: ()=>void;
  onUndo?: ()=>void;
  swapLabel?: string;
  undoDisabled?: boolean
}
export declare function GroupToolbar(props: GroupToolbarProps): HTMLElement;
