export interface ArrangementProps {
  ids: number[];
  mode?: 'main'|'grid'|'split';
  ratio?: number;
  linked?: boolean;
  onChange?: (event:string)=>void
}
export declare function Arrangement(props: ArrangementProps): HTMLElement;
