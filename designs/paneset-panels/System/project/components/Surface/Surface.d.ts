export interface SurfaceProps {
  content: Node | string | (Node | string)[];
  compact?: boolean
}
export declare function Surface(props: SurfaceProps): HTMLElement;
