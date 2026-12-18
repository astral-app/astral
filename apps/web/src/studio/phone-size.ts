import type { PhonePlatform } from './session';

export type PhoneSize = { width: number; height: number };

export type ScreenShape =
	| 'portrait'
	| 'landscape'
	| 'duo-closed'
	| 'duo-half'
	| 'duo-open'
	| 'ipad'
	| 'split';

export type Display = PhoneSize & { top: number; bottom: number; radius: string };

const FRAME = 13;

// The sizes the screens were recorded at: an iPhone 16 and a 1080 × 2400 Android phone at 420 dpi.
const PORTRAITS: Record<PhonePlatform, Display> = {
	ios: { width: 393, height: 852, top: 59, bottom: 34, radius: '54px' },
	android: { width: 411.43, height: 914.29, top: 51.81, bottom: 24, radius: '36px' },
};

const DISPLAYS: Record<PhonePlatform, Partial<Record<ScreenShape, Display>>> = {
	ios: {
		portrait: PORTRAITS.ios,
		landscape: { width: 852, height: 393, top: 0, bottom: 21, radius: '54px' },
		'duo-closed': { width: 466, height: 678, top: 54, bottom: 34, radius: '8px 59px 59px 8px' },
		'duo-half': { width: 669, height: 951, top: 54, bottom: 34, radius: '55px' },
		'duo-open': { width: 669, height: 951, top: 54, bottom: 34, radius: '55px' },
		ipad: { width: 820, height: 1180, top: 24, bottom: 20, radius: '25px' },
	},
	android: {
		portrait: PORTRAITS.android,
		landscape: { width: 914.29, height: 411.43, top: 24, bottom: 0, radius: '36px' },
		split: { width: 411.43, height: 445.14, top: 51.81, bottom: 0, radius: '36px 36px 0 0' },
	},
};

/** The shapes each platform's screen can take, in the order the studio lists them. */
export const SHAPES: Record<PhonePlatform, { shape: ScreenShape; label: string }[]> = {
	ios: [
		{ shape: 'portrait', label: 'Portrait' },
		{ shape: 'landscape', label: 'Landscape' },
		{ shape: 'duo-closed', label: 'iPhone Duo, closed' },
		{ shape: 'duo-half', label: 'iPhone Duo, half open' },
		{ shape: 'duo-open', label: 'iPhone Duo, open' },
		{ shape: 'ipad', label: 'iPad' },
	],
	android: [
		{ shape: 'portrait', label: 'Portrait' },
		{ shape: 'landscape', label: 'Landscape' },
		{ shape: 'split', label: 'Split screen, top half' },
	],
};

/**
 * Whether a platform's screen can take a shape.
 * @param platform The simulated platform.
 * @param shape The shape.
 * @returns True when the platform lists it.
 */
export function fits(platform: PhonePlatform, shape: ScreenShape): boolean {
	return DISPLAYS[platform][shape] !== undefined;
}

/**
 * The phone's display in points, with the insets its system bars take and its corner radii.
 * @param platform The simulated platform.
 * @param shape The screen's shape, portrait by default.
 * @returns The size, insets and radii.
 */
export function displaySize(platform: PhonePlatform, shape: ScreenShape = 'portrait'): Display {
	return DISPLAYS[platform][shape] ?? PORTRAITS[platform];
}

/**
 * The phone's outer size, frame included.
 * @param platform The simulated platform.
 * @param shape The screen's shape, portrait by default.
 * @returns The size.
 */
export function frameSize(platform: PhonePlatform, shape: ScreenShape = 'portrait'): PhoneSize {
	const { width, height } = displaySize(platform, shape);

	return { width: width + 2 * FRAME, height: height + 2 * FRAME };
}
