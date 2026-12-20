import { DEFAULT_LOCALE } from '~/studio/discord-strings/strings';

export type SweepCase = { locale: string; rightToLeft: boolean; scale: number; label: string };

const LONG_LOCALES = ['de', 'fi', 'ru'];
const TALL_LOCALES = ['ja', 'th', 'hi'];
const SWEPT_SCALES = [1.35, 2, 3.1];

/**
 * The language, direction and text size combinations a sweep shows the screen in.
 * @returns The cases, the default first.
 */
export function sweepCases(): SweepCase[] {
	const plain = { rightToLeft: false, scale: 1 };

	return [
		{ ...plain, locale: DEFAULT_LOCALE, label: 'Default' },
		...[...LONG_LOCALES, ...TALL_LOCALES].map((locale) => ({
			...plain,
			locale,
			label: locale,
		})),
		{ locale: DEFAULT_LOCALE, rightToLeft: true, scale: 1, label: 'Right to left' },
		...SWEPT_SCALES.map((scale) => ({
			locale: DEFAULT_LOCALE,
			rightToLeft: false,
			scale,
			label: `Text ${Math.round(scale * 100)}%`,
		})),
		{ locale: 'de', rightToLeft: false, scale: 2, label: 'de, text 200%' },
	];
}
