export interface DisplayPickerProps {
  value?: number;
  items?: string[];
  onChange?: (display: number) => void;
}

export declare function DisplayPicker(props?: DisplayPickerProps): HTMLElement;
