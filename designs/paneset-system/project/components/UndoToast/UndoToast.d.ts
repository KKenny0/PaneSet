export interface UndoToastProps {
  count?: number;
  display?: string;
  valid?: boolean;
  onAction?: (action: "undo" | "dismiss") => void;
}

export declare function UndoToast(props?: UndoToastProps): HTMLElement;
