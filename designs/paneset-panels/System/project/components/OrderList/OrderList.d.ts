export interface OrderListProps {
  ids: number[];
  onMove?: (index:number,direction:number)=>void;
  onRemove?: (id:number)=>void
}
export declare function OrderList(props: OrderListProps): HTMLElement;
