// The addon page's sidebar: who made it, what changed, and the facts.
import type { JSX } from '@solidjs/web';
import { For, Show } from 'solid-js';

import { ChevronRightIcon, CommitIcon, GitHubIcon, WandIcon } from '~/ui/icons';

import { commitUrl, formatDate, formatSize, profileUrl, pullUrl } from './describe';
import { kindLabel } from './tabs';
import type { Author, Release, Addon } from './types';
import { Avatar } from './card';

type CardProps = { title: JSX.Element; children: JSX.Element; class?: string; index: number };
type AuthorRowProps = { author: Author };
type ReleaseEntryProps = { release: Release; latest: boolean };
export type AddonSidebarProps = { addon: Addon };

function Card(props: CardProps) {
	return (
		<section class={`side-card reveal ${props.class ?? ''}`} style={{ '--i': props.index }}>
			<h2>{props.title}</h2>
			{props.children}
		</section>
	);
}

function AuthorRow(props: AuthorRowProps) {
	const inner = () => (
		<>
			<Avatar author={props.author} size='md' />
			<span class='author-name'>{props.author.name}</span>
		</>
	);

	return (
		<Show when={profileUrl(props.author.id)} fallback={<div class='author-row'>{inner()}</div>}>
			{(href) => (
				<a class='author-row' href={href()} target='_blank' rel='noopener noreferrer'>
					{inner()}
					<ChevronRightIcon class='author-go' />
				</a>
			)}
		</Show>
	);
}

/** Flags whether there is more to scroll above and below, so the fades show only where text is hidden. */
function edgeFades(el: HTMLElement) {
	function update() {
		el.toggleAttribute('data-more-above', el.scrollTop > 1);
		el.toggleAttribute('data-more-below', el.scrollTop + el.clientHeight < el.scrollHeight - 1);
	}

	el.addEventListener('scroll', update, { passive: true });
	new ResizeObserver(update).observe(el);
}

const changeLabel = {
	added: 'Added',
	fixed: 'Fixed',
	improved: 'Improved',
	changed: 'Changed',
} as const;

function ReleaseEntry(props: ReleaseEntryProps) {
	const groups = () =>
		(Object.keys(changeLabel) as (keyof typeof changeLabel)[])
			.map((type) => ({
				type,
				changes: props.release.changes.filter((change) => change.type === type),
			}))
			.filter((group) => group.changes.length > 0);

	return (
		<article class='release' data-latest={props.latest || undefined}>
			<div class='release-head'>
				<h3>v{props.release.version}</h3>
				<Show when={props.latest}>
					<span class='latest'>Latest</span>
				</Show>
			</div>
			<p class='release-meta'>
				<time datetime={props.release.date}>{formatDate(props.release.date)}</time>
				<a href={commitUrl(props.release.sha)} target='_blank' rel='noopener noreferrer'>
					<CommitIcon />
					{props.release.sha.slice(0, 7)}
				</a>
			</p>
			<For each={groups()}>
				{(group) => (
					<div class='release-group' data-type={group.type}>
						<p class='release-type'>{changeLabel[group.type]}</p>
						<ul>
							<For each={group.changes}>
								{(change) => (
									<li>
										{change.text}
										<Show when={change.pr}>
											{(pr) => (
												<>
													{' '}
													<a
														href={pullUrl(pr())}
														target='_blank'
														rel='noopener noreferrer'
													>
														#{pr()}
													</a>
												</>
											)}
										</Show>
									</li>
								)}
							</For>
						</ul>
					</div>
				)}
			</For>
		</article>
	);
}

/**
 * An addon page's sidebar: authors, releases and facts.
 * @param props The addon.
 * @returns The sidebar.
 */
export function AddonSidebar(props: AddonSidebarProps) {
	const addon = () => props.addon;

	return (
		<aside class='addon-side'>
			<Show when={addon().authors.length > 0}>
				<Card
					index={4}
					title={
						<>
							{addon().authors.length === 1 ? 'Author' : 'Authors'}
							<Show when={addon().authors.length > 1}>
								<span class='count'>{addon().authors.length}</span>
							</Show>
						</>
					}
				>
					<div class='author-list'>
						<For each={addon().authors}>
							{(author) => <AuthorRow author={author} />}
						</For>
					</div>
				</Card>
			</Show>
			<Show when={addon().releases.length > 0}>
				<Card index={5} title="What's new" class='side-releases'>
					<div class='release-scroll' ref={edgeFades}>
						<div class='timeline'>
							<For each={addon().releases}>
								{(release, index) => (
									<ReleaseEntry release={release} latest={index() === 0} />
								)}
							</For>
						</div>
					</div>
				</Card>
			</Show>
			<Card index={6} title='About'>
				<dl class='facts'>
					<div>
						<dt>Kind</dt>
						<dd>{kindLabel[addon().kind]}</dd>
					</div>
					<div>
						<dt>Version</dt>
						<dd>{addon().version}</dd>
					</div>
					<Show when={addon().updated}>
						{(updated) => (
							<div>
								<dt>Updated</dt>
								<dd>{formatDate(updated())}</dd>
							</div>
						)}
					</Show>
					<div>
						<dt>Size</dt>
						<dd>{formatSize(addon().size)}</dd>
					</div>
					<Show when={addon().minApi}>
						{(api) => (
							<div>
								<dt>Requires</dt>
								<dd>astral API {api()}+</dd>
							</div>
						)}
					</Show>
					<div>
						<dt>Platforms</dt>
						<dd>{addon().platforms.join(', ')}</dd>
					</div>
					<Show when={addon().kind === 'plugin'}>
						<div>
							<dt>Permissions</dt>
							<dd>{addon().permissions.length}</dd>
						</div>
					</Show>
				</dl>
				<a
					class='source-btn'
					href={addon().source}
					target='_blank'
					rel='noopener noreferrer'
					data-variant='secondary'
				>
					<GitHubIcon />
					<span>View source</span>
				</a>
				<Show when={addon().remixable}>
					<a
						class='source-btn'
						href={`/studio?remix=${encodeURIComponent(addon().id)}`}
						data-variant='secondary'
						title='Open a copy in the addon studio as a new project, crediting its authors'
					>
						<WandIcon />
						<span>Remix in studio</span>
					</a>
				</Show>
			</Card>
		</aside>
	);
}
