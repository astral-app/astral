import type { Step } from "./engine.ts";

export type Wiring = {
	add: (block: string, index: number) => void;
	connect: (step: Step, block: string, event: PointerEvent) => void;
	carry: (pointer: string) => void;
	land: (block: string, index: number) => void;
	carried: string | null;
};

export function canLand(carried: string | null, block: string): boolean {
	return carried !== null && block !== carried && !block.startsWith(`${carried}/`);
}
