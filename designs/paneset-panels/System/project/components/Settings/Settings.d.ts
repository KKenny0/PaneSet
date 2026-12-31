export interface SettingsProps {
  initial?: {keys:string[],mods:string[],enabled?:boolean[]};
  onChange?: (values:{keys:string[];mods:string[],enabled:boolean[]})=>void
}
export declare function Settings(props: SettingsProps): HTMLElement;
