import type { Element, ElementContent, Root as Hast } from 'hast';
import remarkFrontmatter from 'remark-frontmatter';
import { toString } from 'mdast-util-to-string';
import type { Root as Mdast } from 'mdast';
import type { Program } from 'estree-jsx';
import { visit } from 'unist-util-visit';
// Compiles a docs page from MDX to Solid JSX: heading ids matching `outline`, highlighted code in the site's
// colours, and plain HTML tags wherever the page doesn't swap one for a component.
import { compile } from '@mdx-js/mdx';
import { walk } from 'estree-walker';
import remarkGfm from 'remark-gfm';

import { createSlugger } from './slug.ts';
import { type Run, highlight } from '../site-wasm.ts';

/** Tags `src/docs/mdx.tsx` replaces with components; every other tag compiles to plain HTML. */
const componentTags = new Set(['a', 'pre']);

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

const INLINE_LANGUAGE = /\{:([\w-]+)\}$/;
const ITALIC = 1;
const BOLD = 2;
const UNDERLINE = 4;

const runStyle = ([, token, flags]: Run) =>
	[
		`color:var(--shiki-${token})`,
		flags & ITALIC ? 'font-style:italic' : '',
		flags & BOLD ? 'font-weight:bold' : '',
		flags & UNDERLINE ? 'text-decoration:underline' : '',
	]
		.filter(Boolean)
		.join(';');

const runSpans = (runs: Run[]): ElementContent[] =>
	runs.map((run) => ({
		type: 'element',
		tagName: 'span',
		properties: { style: runStyle(run) },
		children: [{ type: 'text', value: run[0] }],
	}));

const textOf = (node: Element) =>
	node.children.map((child) => (child.type === 'text' ? child.value : '')).join('');

const fenceLanguage = (code: Element) =>
	(Array.isArray(code.properties.className) ? code.properties.className : [])
		.map(String)
		.find((name) => name.startsWith('language-'))
		?.slice('language-'.length) ?? 'text';

const highlightedBlock = (pre: Element, code: Element) => {
	const language = fenceLanguage(code);
	const lines = highlight(textOf(code).replace(/\n$/, ''), language).lines;
	const meta = (code.data as { meta?: string } | undefined)?.meta?.trim();

	pre.properties = {
		className: ['shiki', 'astral'],
		style: 'background-color:var(--shiki-background);color:var(--shiki-foreground)',
		tabIndex: 0,
		'data-language': language,
		...(meta ? { 'data-title': meta.replace(/^title=(["'])(.*)\1$/, '$2') } : {}),
	};
	code.properties = { className: [`language-${language}`] };
	code.children = lines.flatMap((runs, index): ElementContent[] => [
		...(index > 0 ? [{ type: 'text' as const, value: '\n' }] : []),
		{
			type: 'element',
			tagName: 'span',
			properties: { className: ['line'] },
			children: runSpans(runs),
		},
	]);
};

const highlightedInline = (code: Element) => {
	const text = textOf(code);
	const language = INLINE_LANGUAGE.exec(text)?.[1];

	if (!language) {
		return;
	}

	const [runs = []] = highlight(text.slice(0, -`{:${language}}`.length), language).lines;
	code.properties = { className: ['shiki-inline'] };
	code.children = runSpans(runs);
};

const rehypeHighlight = () => (tree: Hast) => {
	visit(tree, 'element', (node, _index, parent) => {
		if (node.tagName !== 'code') {
			return;
		}

		if (parent && isElement(parent, 'pre')) {
			highlightedBlock(parent, node);
		} else {
			highlightedInline(node);
		}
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
			rehypePlugins: [rehypeHighlight, rehypeDocs],
			recmaPlugins: [recmaNativeTags],
		},
	);

	return String(file);
}
