// Compiles a docs page from MDX to Solid JSX in the site's WASM (`crates/site/src/mdx.rs`): heading ids
// matching `outline`, highlighted code in the site's colours, and plain HTML tags wherever the page
// doesn't swap one for a component (`a` and `pre`, see `src/docs/mdx.tsx`).
import { compileMdx } from '../site-wasm.ts';

/**
 * One page's MDX as a module of Solid JSX.
 * @param source The page's MDX.
 * @param path Its module id, for error messages.
 * @returns The compiled module.
 */
export function compileDoc(source: string, path: string): string {
	return compileMdx(source, path);
}
