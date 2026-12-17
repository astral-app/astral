import type { PhonePlatform } from './session';

export type PhoneSize = { width: number; height: number };

const FRAME = 13;

// The sizes the screens were recorded at: an iPhone 16 and a 1080 × 2400 Android phone at 420 dpi.
const DISPLAYS: Record<PhonePlatform, PhoneSize & { top: number; bottom: number }> = {
	ios: { width: 393, height: 852, top: 59, bottom: 34 },
	android: { width: 411.43, height: 914.29, top: 51.81, bottom: 24 },
};

/**
 * The phone's display in points, with the insets its system bars take.
 * @param platform The simulated platform.
 * @returns The size and insets.
 */
export function displaySize(platform: PhonePlatform): PhoneSize & { top: number; bottom: number } {
	return DISPLAYS[platform];
}

/**
 * The phone's outer size, frame included.
 * @param platform The simulated platform.
 * @returns The size.
 */
export function frameSize(platform: PhonePlatform): PhoneSize {
	const { width, height } = displaySize(platform);

	return { width: width + 2 * FRAME, height: height + 2 * FRAME };
}
