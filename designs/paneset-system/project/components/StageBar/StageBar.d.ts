export interface StageBarProps {
  allowed?: number;
  hidden?: string[];
  blocked?: number;
  active?: boolean;
  pending?: boolean;
  excluded?: boolean;
  onAction?: (action: "output" | "retry" | "exit" | "fold" | "release", value?: string | boolean) => void;
}

export declare function StageBar(props?: StageBarProps): HTMLElement;
