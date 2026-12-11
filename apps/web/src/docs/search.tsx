import { Dialog, DialogBackdrop, DialogContent, DialogTitle } from '@ui-sdk/solid/dialog';
import { For, Show, createMemo, createSignal, onSettled } from 'solid-js';
// ⌘K search over every docs page's headings and text. The index is built with the site and loaded on first open.
import { useNavigate } from '@tanstack/solid-router';

import { FileIcon, SearchIcon, TocIcon } from '~/ui/icons';

import { findPage, sections } from './registry';

type Entry = { page: string; id: string; heading: string; text: string };
type Result = Entry & { title: string; section: string; path: string; score: number };
type SnippetProps = { text: string; query: string };

const [entries, setEntries] = createSignal<Entry[]>();
const load = () =>
	entries() ?? import('virtual:astral-docs/search').then((module) => setEntries(module.default));

/** Every query word must appear; headings and titles weigh more than body text. */
function rank(list: Entry[], query: string): Result[] {
	const words = query.toLowerCase().split(/\s+/).filter(Boolean);

	if (!words.length) {
		return [];
	}

	const results: Result[] = [];

	for (const entry of list) {
		const [section, slug] = entry.page.split('/');
		const page = findPage(section, slug);

		if (!page) {
			continue;
		}

		const title = page.title.toLowerCase();
		const heading = entry.heading.toLowerCase();
		const text = entry.text.toLowerCase();
		let score = 0;

		for (const word of words) {
			const points =
				(heading.includes(word) ? 6 : 0) +
				(title.includes(word) ? (entry.id ? 2 : 8) : 0) +
				(text.includes(word) ? 1 : 0);

			if (!points) {
				score = 0;
				break;
			}

			score += points + (heading.startsWith(word) || title.startsWith(word) ? 2 : 0);
		}

		if (score) {
			results.push({
				...entry,
				title: page.title,
				section: sections.find((entry) => entry.key === section)?.label ?? section,
				path: `/docs/${section}/${slug}`,
				score,
			});
		}
	}

	return results.sort((a, b) => b.score - a.score).slice(0, 24);
}

/** The text around the first query word, with each word marked. */
function Snippet(props: SnippetProps) {
	const parts = createMemo(() => {
		const words = props.query.toLowerCase().split(/\s+/).filter(Boolean);
		const lower = props.text.toLowerCase();
		const at = Math.max(
			0,
			Math.min(...words.map((word) => lower.indexOf(word)).filter((index) => index >= 0)) -
				40,
		);
		const text = `${at ? '…' : ''}${props.text.slice(at, at + 140)}`;
		const pattern = new RegExp(
			`(${words.map((word) => word.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')})`,
			'gi',
		);

		return text.split(pattern).map((part, index) => ({ part, hit: index % 2 === 1 }));
	});

	return (
		<For each={parts()}>{(entry) => (entry.hit ? <mark>{entry.part}</mark> : entry.part)}</For>
	);
}

/**
 * The sidebar's search button and the ⌘K dialog it opens.
 * @returns The button and dialog.
 */
export function DocsSearch() {
	const navigate = useNavigate();
	const [open, setOpen] = createSignal(false);
	const [query, setQuery] = createSignal('');
	const [active, setActive] = createSignal(0);
	const results = createMemo(() => rank(entries() ?? [], query()));
	let list: HTMLDivElement | undefined;

	function show(): void {
		void load();
		setOpen(true);
	}

	onSettled(() => {
		function onKey(event: KeyboardEvent): void {
			if (
				!(
					(event.key === 'k' && (event.metaKey || event.ctrlKey)) ||
					(event.key === '/' &&
						!/INPUT|TEXTAREA/.test((event.target as HTMLElement).tagName))
				)
			) {
				return;
			}

			event.preventDefault();
			show();
		}

		addEventListener('keydown', onKey);

		return () => removeEventListener('keydown', onKey);
	});

	function go(result: Result | undefined): void {
		if (!result) return;

		setOpen(false);
		void navigate({ to: result.path as '/', hash: result.id || undefined });
	}

	function move(by: number): void {
		const count = results().length;

		if (!count) return;

		setActive((active() + by + count) % count);
		list?.querySelector(`[data-index="${active()}"]`)?.scrollIntoView({ block: 'nearest' });
	}

	return (
		<Dialog
			open={open()}
			onOpenChange={(next) => {
				setOpen(next);

				if (!next) {
					setQuery('');
				}
			}}
		>
			<button
				type='button'
				class='docs-search'
				onClick={show}
				onPointerEnter={() => void load()}
			>
				<SearchIcon />
				<span>Search docs</span>
				<kbd>⌘K</kbd>
			</button>
			<DialogBackdrop class='search-backdrop' />
			<DialogContent class='search-dialog' initialFocus='.docs-search-field input'>
				<DialogTitle class='sr-only'>Search docs</DialogTitle>
				<label class='docs-search-field'>
					<SearchIcon />
					<input
						type='search'
						placeholder='Search docs'
						aria-label='Search docs'
						aria-controls='docs-search-results'
						autofocus
						value={query()}
						onInput={(event) => {
							setQuery(event.currentTarget.value);
							setActive(0);
						}}
						onKeyDown={(event) => {
							if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
								event.preventDefault();
								move(event.key === 'ArrowDown' ? 1 : -1);
							} else if (event.key === 'Enter') {
								event.preventDefault();
								go(results()[active()]);
							}
						}}
					/>
					<kbd>Esc</kbd>
				</label>
				<div
					class='search-results'
					id='docs-search-results'
					role='listbox'
					ref={(element) => (list = element)}
				>
					<Show
						when={results().length}
						fallback={
							<p class='search-empty'>
								{query().trim()
									? entries()
										? 'No results.'
										: 'Loading…'
									: 'Type to search every page.'}
							</p>
						}
					>
						<For each={results()}>
							{(result, index) => (
								<button
									type='button'
									role='option'
									class='search-result'
									data-index={index()}
									aria-selected={active() === index() ? 'true' : 'false'}
									onPointerMove={() => setActive(index())}
									onClick={() => go(result)}
								>
									{result.id ? <TocIcon /> : <FileIcon />}
									<span class='search-result-main'>
										<span class='search-result-title'>
											{result.heading || result.title}
											<small>
												{result.section} › {result.title}
											</small>
										</span>
										<Show when={result.text}>
											<span class='search-result-text'>
												<Snippet text={result.text} query={query()} />
											</span>
										</Show>
									</span>
								</button>
							)}
						</For>
					</Show>
				</div>
			</DialogContent>
		</Dialog>
	);
}
