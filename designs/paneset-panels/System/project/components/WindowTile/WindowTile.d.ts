export interface WindowTileProps {
  id: number;
  index?: number;
  hotkey?: string;
  focused?: boolean;
  onPress?: (e:MouseEvent)=>void
}
export declare function WindowTile(props: WindowTileProps): HTMLElement;
