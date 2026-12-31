export interface SearchBoxProps {
  value?: string;
  hint?: string;
  onChange?: (value:string)=>void
}
export declare function SearchBox(props: SearchBoxProps): HTMLElement;
