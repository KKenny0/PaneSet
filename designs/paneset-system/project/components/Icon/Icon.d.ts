import type { IconName } from "../src/model";

export interface IconProps {
  name?: IconName;
  size?: 14 | 16 | 18 | 20 | 24;
}

export declare function Icon(props?: IconProps): SVGSVGElement;
