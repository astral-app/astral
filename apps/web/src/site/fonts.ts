// The latin files of the self-hosted fonts in ui/styles/fonts.css, for routes to preload.
import displayFont from '@fontsource-variable/bricolage-grotesque/files/bricolage-grotesque-latin-opsz-normal.woff2?url';
import bodyFont from '@fontsource-variable/figtree/files/figtree-latin-wght-normal.woff2?url';
import monoFont from '@fontsource/fira-code/files/fira-code-latin-400-normal.woff2?url';

export const fonts = { body: bodyFont, display: displayFont, mono: monoFont };

/**
 * A head link that fetches a font before the CSS asking for it arrives.
 * @param href The woff2 file.
 * @returns The link.
 */
export const preloadFont = (href: string) =>
	({ rel: 'preload', as: 'font', type: 'font/woff2', href, crossorigin: '' }) as const;
