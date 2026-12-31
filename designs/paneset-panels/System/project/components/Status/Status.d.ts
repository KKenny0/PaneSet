export interface StatusProps {
  text: string;
  tone?: 'normal'|'ok'|'warning'|'alert'
}
export declare function Status(props: StatusProps): HTMLElement;
