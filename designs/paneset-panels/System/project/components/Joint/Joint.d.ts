export interface JointProps {
  kind?: 'child'|'tight'|'pair';
  axis?: 'x'|'y';
  progress?: number
}
export declare function Joint(props: JointProps): HTMLElement & {setProgress(v: number): void; animateTo(v: number, slow?: boolean): void; refresh(): void};
