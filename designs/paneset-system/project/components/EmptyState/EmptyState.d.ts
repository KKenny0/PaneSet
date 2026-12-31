export type EmptyStateKind = "start" | "search" | "display";

export interface EmptyStateProps {
  kind?: EmptyStateKind;
  onAction?: (kind: EmptyStateKind) => void;
}

export declare function EmptyState(props?: EmptyStateProps): HTMLElement;
