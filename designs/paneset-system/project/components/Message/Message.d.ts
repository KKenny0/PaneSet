export interface MessageProps {
  tone?: "ok" | "error" | "warn" | "info";
  text?: string;
  action?: string;
  onClick?: (event: MouseEvent) => void;
}

export declare function Message(props?: MessageProps): HTMLElement;
