export interface SwitchProps {
  text: string;
  checked: boolean;
  onChange?: (checked:boolean)=>void
}
export declare function Switch(props: SwitchProps): HTMLElement;
