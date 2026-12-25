declare module '*/target/studio/painter.js' {
	export class Painter {
		load(
			shapes: string,
			scrollers: string,
			size: Float64Array,
			offsets: Float32Array,
			hidden: string[],
			rightToLeft: boolean,
			pack: string | undefined,
		): string[];
		scroll(offsets: Float32Array): void;
		paint(regions: Float32Array): string[];
		copy(photo: HTMLCanvasElement, left: number, top: number): boolean;
		layers(): Float32Array;
		sources(): string[];
		free(): void;
	}

	export class Gpu {
		static open(
			tool: (name: string, input: string) => string,
			source: (uri: string) => string,
			failed: (message: string) => void,
			lost: (reason: string) => void,
		): Promise<Gpu | undefined>;
		painter(canvas: HTMLCanvasElement): Painter | undefined;
		has_picture(source: string): boolean;
		forget(source: string): void;
		picture(source: string, bitmap: ImageBitmap): void;
		moves(source: string): void;
		clear_text(): void;
	}

	export default function init(): Promise<unknown>;
}
