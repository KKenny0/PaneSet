export interface IconButtonProps {
  name: string;
  title: string;
  onPress?: (e: MouseEvent) => void
}
export declare function IconButton(props: IconButtonProps): HTMLElement;
