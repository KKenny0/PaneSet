export interface ThemePickerProps {
  value?: 0 | 1 | 2;
  onChange?: (value: 0 | 1 | 2) => void;
}

export declare function ThemePicker(props?: ThemePickerProps): HTMLElement;
