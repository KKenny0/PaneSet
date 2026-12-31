import type { IconName } from "../src/model";

export interface ButtonProps {
  label: string;
  icon?: IconName;
  kind?: "main" | "quiet" | "soft" | "outline" | "danger";
  compact?: boolean;
  iconOnly?: boolean;
  disabled?: boolean;
  pressed?: boolean;
  tip?: string;
  id?: string;
  onClick?: (event: MouseEvent) => void;
}

export declare function Button(props: ButtonProps): HTMLElement;
