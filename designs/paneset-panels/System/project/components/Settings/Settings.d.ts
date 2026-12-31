export interface SettingsProps {
  initial?: {keys:string[],mods:string[]};
  onChange?: (values:{keys:string[];mods:string[]})=>void
}
export declare function Settings(props: SettingsProps): HTMLElement;
