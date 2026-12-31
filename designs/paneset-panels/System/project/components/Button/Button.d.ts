export interface ButtonProps {
  text: string;
  variant?: 'plain' | 'subtle' | 'primary' | 'danger' | 'text';
  icon?: string;
  keys?: string;
  disabled?: boolean;
  onPress?: (e: MouseEvent) => void
}
export declare function Button(props: ButtonProps): HTMLElement;
