export interface MessageProps {
  text: string;
  tone?: 'normal'|'ok'|'warning'|'alert'
}
export declare function Message(props: MessageProps): HTMLElement;
