export interface KeyEditorProps {
  label: string;
  keys: string;
  occupied?: string[];
  onSave?: (candidate:string)=>boolean | void
}
export declare function KeyEditor(props: KeyEditorProps): HTMLElement;
