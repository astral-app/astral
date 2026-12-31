export type App = { name: string; opens: Array<string> };

export type Device = { width?: number; height?: number; top?: number; bottom?: number; left?: number; right?: number; fold?: Fold | null; model?: string | null; system?: string | null; appearance?: string; theme?: string | null; android?: boolean; font_scale?: number; reduced_motion?: boolean; locale?: string; discord_version?: string; silent?: boolean; push?: boolean; apps?: Array<App> };

export type Fold = { state: string; angle: number };
