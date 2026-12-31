export interface SwitchProps {
  label?: string;
  value?: boolean;
  disabled?: boolean;
  id?: string;
  onChange?: (enabled: boolean) => void;
}

export declare function Switch(props?: SwitchProps): HTMLElement;
