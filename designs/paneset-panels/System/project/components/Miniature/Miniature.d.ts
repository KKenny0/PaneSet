export interface MiniatureProps {
  count?: number;
  layout?: 'main'|'grid'|'split';
  linked?: boolean;
  ratio?: number
}
export declare function Miniature(props: MiniatureProps): HTMLElement;
