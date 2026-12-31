export interface SettingRowProps {
  label?: string;
  description?: string | null;
  control?: Element;
  error?: boolean;
}

export declare function SettingRow(props?: SettingRowProps): HTMLElement;
