export interface KeyEditorProps {
  label?: string;
  value?: string;
  id?: string;
  enabled?: boolean;
  validate?: (keys: string) => string;
  onChange?: (keys: string) => void;
}

export declare function KeyEditor(props?: KeyEditorProps): HTMLElement;
