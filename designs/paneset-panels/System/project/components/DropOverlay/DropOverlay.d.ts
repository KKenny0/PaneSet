export interface DropOverlayProps {
  modifiers?: Array<"Ctrl"|"Alt"|"Shift"|"Win">;
  onDrop?: (id:number)=>void
}
export declare function DropOverlay(props: DropOverlayProps): HTMLElement;
