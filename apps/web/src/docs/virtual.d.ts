declare module 'virtual:astral-docs' {
	import type { JSX } from '@solidjs/web';

	type Section = 'user' | 'developer' | 'sdk';
	/** Whatever props each MDX component takes. */
	type MdxComponent = (props: never) => JSX.Element;
	type BodyProps = { components?: Record<string, MdxComponent> };
	type PageModule = { default: PageBody };

	/** A page's compiled MDX. */
	export type PageBody = (props: BodyProps) => JSX.Element;

	export const sections: { key: Section; label: string; home: string }[];
	export const pages: {
		section: Section;
		slug: string;
		title: string;
		description: string;
		/** A name from `src/ui/icons.tsx`, kebab-cased without `Icon`: `plug`, `arrow-right`. */
		icon?: string;
		group: string;
		groupIcon?: string;
		/** The page's `##` and `###` headings, in order. */
		toc: { id: string; title: string; depth: number }[];
		/** ISO date of the source's last commit. */
		updated?: string;
		/** "Edit on GitHub", or the generated page's source. */
		edit: string;
		generated: boolean;
	}[];
	export const loaders: Record<string, () => Promise<PageModule>>;
}

declare module 'virtual:astral-docs/search' {
	const entries: { page: string; id: string; heading: string; text: string }[];

	export default entries;
}

declare module 'virtual:astral-docs/sdk-links' {
	export const sdkLinks: Record<string, string>;
}

declare module 'virtual:astral-docs/compat' {
	export const compat: {
		platform: 'ios' | 'android';
		channel: string;
		build: string;
		supported: boolean;
		missingProperties: string[];
		missingHooks: string[];
	}[];
}

declare module 'virtual:astral-docs/engine' {
	/** The bytes a first visit downloads for the studio's engine, known once the site is built. */
	export const engineDownload: number | undefined;
}
