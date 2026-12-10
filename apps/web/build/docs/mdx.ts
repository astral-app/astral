import { type ShikiTransformer, createCssVariablesTheme } from 'shiki';
import type { Element, ElementContent, Root as Hast } from 'hast';
import remarkFrontmatter from 'remark-frontmatter';
import { toString } from 'mdast-util-to-string';
import type { Root as Mdast } from 'mdast';
import rehypeShiki from '@shikijs/rehype';
import type { Program } from 'estree-jsx';
import { visit } from 'unist-util-visit';
// Compiles a docs page from MDX to Solid JSX: heading ids matching `outline`, Shiki in the site's
// colours, and plain HTML tags wherever the page doesn't swap one for a component.
import { compile } from '@mdx-js/mdx';
import { walk } from 'estree-walker';
import remarkGfm from 'remark-gfm';

import { createSlugger } from './slug.ts';
import { luals } from './luals.ts';

/** Tags `src/docs/mdx.tsx` replaces with components; every other tag compiles to plain HTML. */
const componentTags = new Set(['a', 'pre']);

const theme = createCssVariablesTheme({
	name: 'astral',
	variablePrefix: '--shiki-',
	fontStyle: true,
});

/** Gives `##` and `###` headings the ids `outline` computes. */
const remarkHeadingIds = () => (tree: Mdast) => {
	const slug = createSlugger();

	for (const node of tree.children) {
		if (node.type !== 'heading') {
			continue;
		}

		const id = slug(toString(node));

		node.data = { ...node.data, hProperties: { ...node.data?.hProperties, id } };
	}
};

const isElement = (node: unknown, tag: string): node is Element =>
	(node as Element)?.type === 'element' && (node as Element).tagName === tag;

/**
 * Shiki wraps inline code in a nested root and a `<span class="shiki">`. Solid's compiler can't take the
 * fragment a nested root becomes, so the highlighted `<code>` replaces both.
 */
const rehypeInlineCode = () => (tree: Hast) => {
	visit(tree, 'element', (node) => {
		// hast's types don't allow a root inside an element, which is exactly what Shiki leaves.
		const children = node.children as (ElementContent | Hast)[];

		node.children = children.flatMap((child) => {
			if (child.type !== 'root') {
				return [child];
			}

			const wrapper = child.children.find((entry) => isElement(entry, 'span'));
			const code = wrapper?.children.find((entry) => isElement(entry, 'code'));

			if (!code) {
				return child.children as ElementContent[];
			}

			// Inline code is one line: keep its tokens, not the line wrapper.
			const line = code.children.find((entry) => isElement(entry, 'span'));

			code.properties = { className: ['shiki-inline'] };
			code.children = line?.children ?? code.children;

			return [code];
		});
	});
};

/** Links each heading to itself and wraps tables so they scroll sideways on a phone. */
const rehypeDocs = () => (tree: Hast) => {
	visit(tree, 'element', (node, index, parent) => {
		if (/^h[23]$/.test(node.tagName) && node.properties.id) {
			node.properties.className = [`doc-${node.tagName}`];
			node.children = [
				{
					type: 'element',
					tagName: 'a',
					properties: { href: `#${node.properties.id}`, className: ['doc-anchor'] },
					children: node.children,
				},
			];
		}

		if (
			node.tagName === 'table' &&
			parent &&
			index !== undefined &&
			!isElement(parent, 'div')
		) {
			parent.children[index] = {
				type: 'element',
				tagName: 'div',
				properties: { className: ['doc-table'] },
				children: [node],
			};
		}
	});
};

/** A fence's words after the language are its title: ```lua main.lua. Pluto's `fn` reads as a keyword. */
const codeMeta: ShikiTransformer = {
	name: 'astral-code-meta',
	pre(node) {
		node.properties['data-language'] = this.options.lang;
		const title = this.options.meta?.__raw?.trim();

		if (title) {
			node.properties['data-title'] = title.replace(/^title=(["'])(.*)\1$/, '$2');
		}
	},
	span(node, _line, _col, _lineElement, token) {
		if (
			token.content.trim() === 'fn' &&
			(this.options.lang === 'lua' || this.options.lang === 'pluto')
		) {
			node.properties.style = 'color:var(--shiki-token-keyword)';
		}
	},
};

/** MDX writes `<_components.p>` for every tag; Solid would call those strings, so plain tags go back to JSX. */
const recmaNativeTags = () => (tree: Program) => {
	walk(tree, {
		enter(node) {
			if (
				node.type !== 'JSXMemberExpression' ||
				node.object.type !== 'JSXIdentifier' ||
				node.object.name !== '_components'
			) {
				return;
			}

			const tag = node.property.name;

			if (/^[a-z]/.test(tag) && !componentTags.has(tag)) {
				this.replace({ type: 'JSXIdentifier', name: tag });
			}
		},
	});
};

/**
 * One page's MDX as a module of Solid JSX.
 * @param source The page's MDX.
 * @param path Its module id, for error messages.
 * @returns The compiled module.
 */
export async function compileDoc(source: string, path: string): Promise<string> {
	const file = await compile(
		{ value: source, path },
		{
			jsx: true,
			// Solid takes `class` and CSS property names, as HTML does.
			elementAttributeNameCase: 'html',
			stylePropertyNameCase: 'css',
			remarkPlugins: [remarkGfm, remarkFrontmatter, remarkHeadingIds],
			rehypePlugins: [
				[
					rehypeShiki,
					{
						theme,
						defaultLanguage: 'text',
						fallbackLanguage: 'text',
						lazy: true,
						langs: [luals],
						// `astral.Color{:luals}` highlights inline code, as the SDK reference's types do.
						inline: 'tailing-curly-colon',
						addLanguageClass: true,
						transformers: [codeMeta],
					},
				],
				rehypeInlineCode,
				rehypeDocs,
			],
			recmaPlugins: [recmaNativeTags],
		},
	);

	return String(file);
}
