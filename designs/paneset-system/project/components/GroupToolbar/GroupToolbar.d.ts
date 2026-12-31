export interface GroupToolbarProps {
  count?: number;
  sync?: boolean;
  eligible?: boolean;
  onAction?: (action: "sync" | "swap" | "dissolve", sync: boolean) => void;
}

export declare function GroupToolbar(props?: GroupToolbarProps): HTMLElement;
