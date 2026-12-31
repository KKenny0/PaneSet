export interface UndoToastProps {
  text: string;
  onUndo?: ()=>void
}
export declare function UndoToast(props: UndoToastProps): HTMLElement;
