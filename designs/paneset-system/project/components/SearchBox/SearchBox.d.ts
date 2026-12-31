export interface SearchBoxProps {
  value?: string;
  placeholder?: string;
  onChange?: (query: string) => void;
  onKey?: (event: KeyboardEvent) => void;
}

export declare function SearchBox(props?: SearchBoxProps): HTMLElement;
