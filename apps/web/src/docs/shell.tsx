// Here, not in the route file: a route file's CSS ships with the root bundle on every page.
import '~/docs/docs.css';
import '~/docs/mdx/mdx.css';
import '~/docs/search.css';

import {
	Menu,
	MenuContent,
	MenuGroup,
	MenuGroupLabel,
	MenuItem,
	MenuTrigger,
} from '@ui-sdk/solid/menu';
import { For, Loading, Show, createSignal, onSettled } from 'solid-js';
import { Link } from '@tanstack/solid-router';
import type { JSX } from '@solidjs/web';

import {
	ChevronLeftIcon,
	ChevronRightIcon,
	ClockIcon,
	CopyIcon,
	FileIcon,
	MenuIcon,
	PencilIcon,
	TocIcon,
} from '~/ui/icons';
import { ScrollPane } from '~/ui/scroll-area';
import { SlidingNav } from '~/ui/sliding-nav';
import { toast } from '~/ui';

import { type DocPage, groupsOf, pageBody, pagePath, pages, sections } from './registry';
import { components } from './mdx/components';
import { DocsSearch } from './search';
import { DocIcon } from './icon';

type PageProps = { page: DocPage };
type PageLinkProps = PageProps & { class?: string; children: JSX.Element };
type SidebarProps = { section: string };

function PageLink(props: PageLinkProps) {
	return (
		<Link
			to='/docs/$section/$slug'
			params={{ section: props.page.section, slug: props.page.slug }}
			class={props.class}
			activeProps={{ 'aria-current': 'page' }}
		>
			{props.children}
		</Link>
	);
}

function Sidebar(props: SidebarProps) {
	return (
		<nav class='docs-sidebar' aria-label='Docs pages'>
			<ScrollPane contentClass='docs-sidebar-list'>
				<DocsSearch />
				<For each={groupsOf(props.section)}>
					{(entry) => (
						<div class='docs-group'>
							<Show when={entry.group}>
								<p class='docs-group-label'>
									<DocIcon name={entry.icon} />
									{entry.group}
								</p>
							</Show>
							<For each={entry.pages}>
								{(page) => (
									<PageLink page={page} class='docs-link'>
										<DocIcon name={page.icon} />
										<span>{page.title}</span>
									</PageLink>
								)}
							</For>
						</div>
					)}
				</For>
			</ScrollPane>
		</nav>
	);
}

function Toc(props: PageProps) {
	const [active, setActive] = createSignal(props.page.toc[0]?.id);

	// Highlight the heading nearest the top of the viewport.
	onSettled(() => {
		const observer = new IntersectionObserver(
			(entries) => {
				const visible = entries.filter((entry) => entry.isIntersecting);

				if (visible[0]) {
					setActive(visible[0].target.id);
				}
			},
			{ rootMargin: '0px 0px -70% 0px' },
		);

		for (const item of props.page.toc) {
			const heading = document.getElementById(item.id);

			if (heading) {
				observer.observe(heading);
			}
		}

		return () => observer.disconnect();
	});

	return (
		<aside class='docs-toc' aria-label='On this page'>
			<Show when={props.page.toc.length}>
				<p class='docs-toc-label'>
					<TocIcon />
					On this page
				</p>
				<ScrollPane contentClass='docs-toc-list'>
					<For each={props.page.toc}>
						{(item) => (
							<a
								href={`#${item.id}`}
								data-depth={item.depth}
								aria-current={active() === item.id ? 'location' : undefined}
							>
								{item.title}
							</a>
						)}
					</For>
				</ScrollPane>
			</Show>
		</aside>
	);
}

function Pager(props: PageProps) {
	const siblings = () => pages.filter((page) => page.section === props.page.section);
	const index = () => siblings().indexOf(props.page);

	return (
		<nav class='docs-pager' aria-label='Previous and next page'>
			<Show when={siblings()[index() - 1]} fallback={<span />}>
				{(prev) => (
					<PageLink page={prev()} class='pager-card'>
						<ChevronLeftIcon />
						<span>
							<small>Previous</small>
							{prev().title}
						</span>
					</PageLink>
				)}
			</Show>
			<Show when={siblings()[index() + 1]}>
				{(next) => (
					<PageLink page={next()} class='pager-card pager-next'>
						<span>
							<small>Next</small>
							{next().title}
						</span>
						<ChevronRightIcon />
					</PageLink>
				)}
			</Show>
		</nav>
	);
}

/** "Copy page" and "View as Markdown": the page as the `.md` file the build writes beside it. */
function PageActions(props: PageProps) {
	const markdown = () => `${pagePath(props.page)}.md`;

	async function copy(): Promise<void> {
		const text = await fetch(markdown()).then((response) => response.text());

		await navigator.clipboard.writeText(text);
		toast.success('Page copied as Markdown');
	}

	return (
		<div class='docs-actions'>
			<button
				type='button'
				class='docs-action'
				data-variant='secondary'
				data-size='sm'
				onClick={copy}
			>
				<CopyIcon />
				<span>Copy page</span>
			</button>
			<a
				class='docs-action'
				data-variant='ghost'
				data-size='sm'
				href={markdown()}
				target='_blank'
				rel='noreferrer'
			>
				<FileIcon />
				<span>Markdown</span>
			</a>
		</div>
	);
}

const dateFormat = new Intl.DateTimeFormat('en', {
	year: 'numeric',
	month: 'long',
	day: 'numeric',
});

function PageFooter(props: PageProps) {
	return (
		<footer class='docs-meta'>
			<a href={props.page.edit} target='_blank' rel='noreferrer'>
				<PencilIcon />
				{props.page.generated ? 'View source on GitHub' : 'Edit on GitHub'}
			</a>
			<Show when={props.page.updated}>
				{(updated) => (
					<span>
						<ClockIcon />
						Updated {dateFormat.format(new Date(updated()))}
					</span>
				)}
			</Show>
		</footer>
	);
}

/**
 * The section tabs and the phone's page menu; kept across pages so the tab pill slides.
 * @param props The current page.
 * @returns The bar.
 */
export function DocsTop(props: PageProps) {
	return (
		<div class='docs-top'>
			<SlidingNav class='nav-seg docs-tabs' aria-label='Docs'>
				<For each={sections}>
					{(section) => (
						<Link
							to='/docs/$section/$slug'
							params={{ section: section.key, slug: section.home }}
							class='nav-item'
							aria-current={props.page.section === section.key ? 'page' : undefined}
						>
							{section.label}
						</Link>
					)}
				</For>
			</SlidingNav>
			<Menu>
				<MenuTrigger
					class='docs-pages-btn'
					data-variant='secondary'
					data-size='sm'
					aria-label='Pages'
				>
					<MenuIcon />
					<span>Pages</span>
				</MenuTrigger>
				<MenuContent side='bottom' align='end' sideOffset={8} class='docs-pages-menu'>
					<For each={groupsOf(props.page.section)}>
						{(entry) => (
							<MenuGroup>
								<Show when={entry.group}>
									<MenuGroupLabel>{entry.group}</MenuGroupLabel>
								</Show>
								<For each={entry.pages}>
									{(page) => (
										<MenuItem
											render={(itemProps) => (
												<Link
													{...itemProps}
													to='/docs/$section/$slug'
													params={{
														section: page.section,
														slug: page.slug,
													}}
												/>
											)}
										>
											{page.title}
										</MenuItem>
									)}
								</For>
							</MenuGroup>
						)}
					</For>
				</MenuContent>
			</Menu>
		</div>
	);
}

/**
 * A docs page with its sidebar, table of contents and pager; the page may change under it.
 * @param props The page.
 * @returns The page's layout.
 */
export function DocsShell(props: PageProps) {
	// The sidebar outlives page changes, so its scroll position stays put; a new section starts it fresh.
	// The article and TOC are keyed on the page and rebuilt.
	return (
		<div class='docs-grid'>
			<For each={[props.page.section]}>{(section) => <Sidebar section={section} />}</For>
			<For each={[props.page]}>{(page) => <Article page={page} />}</For>
			<For each={[props.page]}>{(page) => <Toc page={page} />}</For>
		</div>
	);
}

function Article(props: PageProps) {
	const Body = pageBody(props.page);

	return (
		<article class='docs-article'>
			<header class='docs-head'>
				<Show when={props.page.icon}>
					<span class='docs-head-icon'>
						<DocIcon name={props.page.icon} />
					</span>
				</Show>
				<h1>{props.page.title}</h1>
				<Show when={props.page.description}>
					<p>{props.page.description}</p>
				</Show>
				<PageActions page={props.page} />
			</header>
			<div class='prose'>
				<Loading>
					<Body components={components} />
				</Loading>
			</div>
			<PageFooter page={props.page} />
			<Pager page={props.page} />
		</article>
	);
}
