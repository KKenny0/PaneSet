export interface LayoutPreviewProps {
  layout?: 'main'|'aux'|'grid'|'split'|'rows'|'columns';
  count?: number;
  ratio?: number;
  showOrder?: boolean;
  selected?: number;
  labels?: string[]
}
export declare function LayoutPreview(props: LayoutPreviewProps): HTMLElement;
