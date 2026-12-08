import type { LiquidGlassOptions } from "@surdeddd/liquidglass";

const DARK = { tint: "#141418", adaptive: false, radius: "auto", shape: "squircle" } as const;

export const BAR: LiquidGlassOptions = { ...DARK, preset: "frosted", tintOpacity: 0.5, physics: false };
export const CONTROL: LiquidGlassOptions = { ...DARK, preset: "clear", tint: "#ffffff", tintOpacity: 0.08, physics: { press: true, hover: true } };
export const THUMB: LiquidGlassOptions = { ...DARK, preset: "clear", tint: "#ffffff", tintOpacity: 0.16, physics: { press: true } };
