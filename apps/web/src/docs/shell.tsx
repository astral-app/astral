import type { JSX } from "@solidjs/web";
import { Link } from "@tanstack/solid-router";
import { Menu, MenuContent, MenuItem, MenuTrigger } from "@ui-sdk/solid/menu";
import { For, Show, createMemo, createSignal, onSettled } from "solid-js";
import { SlidingNav } from "~/ui/sliding-nav";
import { ChevronLeftIcon, ChevronRightIcon, MenuIcon, SearchIcon, TocIcon } from "~/ui/icons";
import { type DocPage, pages, sections } from "./registry";

function PageLink(props: { page: DocPage; class?: string; children: JSX.Element }) {
	return (
		<Link
			to="/docs/$section/$slug"
			params={{ section: props.page.section, slug: props.page.slug }}
			class={props.class}
			activeProps={{ "aria-current": "page" }}
		>
			{props.children}
		</Link>
	);
}

function Sidebar(props: { section: string }) {
	const [query, setQuery] = createSignal("");
	const groups = createMemo(() => {
		const needle = query().trim().toLowerCase();
		const visible = pages.filter(
			(page) => page.section === props.section && (!needle || `${page.title} ${page.lede}`.toLowerCase().includes(needle)),
		);
		return [...new Set(visible.map((page) => page.group))].map((group) => ({
			group,
			pages: visible.filter((page) => page.group === group),
		}));
	});
	return (
		<nav class="docs-sidebar" aria-label="Docs pages">
			<label class="docs-search">
				<SearchIcon />
				<input type="search" placeholder="Search" aria-label="Search docs" onInput={(event) => setQuery(event.currentTarget.value)} />
			</label>
			<For each={groups()} fallback={<p class="docs-empty">No pages match.</p>}>
				{(entry) => (
					<div class="docs-group">
						<p class="docs-group-label">{entry.group}</p>
						<For each={entry.pages}>
							{(page) => (
								<PageLink page={page} class="docs-link">
									{page.title}
								</PageLink>
							)}
						</For>
					</div>
				)}
			</For>
		</nav>
	);
}

function Toc(props: { page: DocPage }) {
	const [active, setActive] = createSignal(props.page.toc[0]?.id);
	// Highlight the heading nearest the top of the viewport.
	onSettled(() => {
		const observer = new IntersectionObserver(
			(entries) => {
				const visible = entries.filter((entry) => entry.isIntersecting);
				if (visible[0]) setActive(visible[0].target.id);
			},
			{ rootMargin: "0px 0px -70% 0px" },
		);
		for (const item of props.page.toc) {
			const heading = document.getElementById(item.id);
			if (heading) observer.observe(heading);
		}
		return () => observer.disconnect();
	});
	return (
		<aside class="docs-toc" aria-label="On this page">
			<p class="docs-toc-label">
				<TocIcon />
				On this page
			</p>
			<For each={props.page.toc}>
				{(item) => (
					<a href={`#${item.id}`} aria-current={active() === item.id ? "location" : undefined}>
						{item.title}
					</a>
				)}
			</For>
		</aside>
	);
}

function Pager(props: { page: DocPage }) {
	const siblings = () => pages.filter((page) => page.section === props.page.section);
	const index = () => siblings().indexOf(props.page);
	return (
		<nav class="docs-pager" aria-label="Previous and next page">
			<Show when={siblings()[index() - 1]} fallback={<span />}>
				{(prev) => (
					<PageLink page={prev()} class="pager-card">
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
					<PageLink page={next()} class="pager-card pager-next">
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

export function DocsShell(props: { page: DocPage }) {
	return (
		<div class="docs wrap">
			<div class="docs-top">
				<SlidingNav class="nav-seg docs-tabs" aria-label="Docs">
					<For each={sections}>
						{(section) => (
							<Link
								to="/docs/$section/$slug"
								params={{ section: section.key, slug: section.home }}
								class="nav-item"
								aria-current={props.page.section === section.key ? "page" : undefined}
							>
								{section.label}
							</Link>
						)}
					</For>
				</SlidingNav>
				<Menu>
					<MenuTrigger class="docs-pages-btn" data-variant="secondary" data-size="sm">
						<MenuIcon />
						<span>Pages</span>
					</MenuTrigger>
					<MenuContent side="bottom" align="end" sideOffset={8}>
						<For each={pages.filter((page) => page.section === props.page.section)}>
							{(page) => (
								<MenuItem
									render={(itemProps) => (
										<Link {...itemProps} to="/docs/$section/$slug" params={{ section: page.section, slug: page.slug }} />
									)}
								>
									{page.title}
								</MenuItem>
							)}
						</For>
					</MenuContent>
				</Menu>
			</div>
			<div class="docs-grid">
				<Sidebar section={props.page.section} />
				<article class="docs-article">
					<header class="docs-head">
						<h1>{props.page.title}</h1>
						<p>{props.page.lede}</p>
					</header>
					<div class="prose">{props.page.body()}</div>
					<Pager page={props.page} />
				</article>
				<Toc page={props.page} />
			</div>
		</div>
	);
}
