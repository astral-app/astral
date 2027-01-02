// Here, not in the route file: a route file's CSS ships with the root bundle on every page.
import '~/addons/addons.css';
import '~/addons/addon-page.css';

import { Link } from '@tanstack/solid-router';
import { For, onSettled, Show } from 'solid-js';

import { ChevronLeftIcon, DownloadIcon, LinkIcon, PhoneIcon } from '~/ui/icons';
import { Tooltip, toast } from '~/ui';

import { addons } from './catalog';
import { formatDate, formatSize, tagsOf } from './describe';
import { tabOf } from './tabs';
import type { Addon } from './types';
import { AddonCard, AddonGlyph, Tag } from './card';
import { installUrl } from './install-link';
import { openInApp } from './open-in-app';
import { resumeSend, send } from './send-to-phone';
import { AddonSidebar } from './sidebar';
import { AddonBody } from './previews';
import { LinkFormChoice } from './link-form';

type BlurTitleProps = { text: string };
export type AddonPageProps = { addon: Addon };

/** The title, a word at a time out of a blur. */
function BlurTitle(props: BlurTitleProps) {
	return (
		<h1 class='blur-title' aria-label={props.text}>
			<For each={props.text.split(' ')}>
				{(word, index) => (
					<span aria-hidden='true' style={{ '--w': index() }}>
						{word}
					</span>
				)}
			</For>
		</h1>
	);
}

async function copyLink() {
	await navigator.clipboard.writeText(location.href);
	toast.success('Link copied');
}

/** Up to three other addons of the same kind that share the first area, most recently updated first. */
function related(addon: Addon) {
	const area = tagsOf(addon)[0];

	return addons
		.filter(
			(other) =>
				other.id !== addon.id &&
				other.kind === addon.kind &&
				(!area || addon.kind === 'bundle' || tagsOf(other).includes(area)),
		)
		.sort((a, b) => (b.updated ?? '').localeCompare(a.updated ?? ''))
		.slice(0, 3);
}

const keyOf = (addon: Addon) => `${addon.kind}.${addon.id}`;

/** What a bundle holds, or the bundles that hold an addon. */
function linked(addon: Addon) {
	return addon.kind === 'bundle'
		? addons.filter((other) => addon.includes?.includes(keyOf(other)))
		: addons.filter((other) => other.includes?.includes(keyOf(addon)));
}

/**
 * An addon's page: header, body, sidebar and related addons.
 * @param props The addon.
 * @returns The page.
 */
export function AddonPage(props: AddonPageProps) {
	const addon = () => props.addon;
	const tab = () => tabOf(addon().kind);

	onSettled(() => {
		openInApp(props.addon.id);
		resumeSend(props.addon);
	});

	return (
		<div class='addon-page wrap'>
			<header class='addon-header'>
				<Link to={tab().path} class='crumb reveal' style={{ '--i': 0 }}>
					<ChevronLeftIcon />
					{tab().label}
				</Link>
				<div class='addon-id'>
					<span class='reveal' style={{ '--i': 0 }}>
						<AddonGlyph addon={addon()} size='lg' />
					</span>
					<div class='addon-title'>
						<BlurTitle text={addon().name} />
						<p class='addon-meta reveal' style={{ '--i': 1 }}>
							<span>v{addon().version}</span>
							<Show when={addon().updated}>
								{(updated) => <span>Updated {formatDate(updated())}</span>}
							</Show>
							<span>{formatSize(addon().size)}</span>
						</p>
					</div>
					<div class='addon-actions reveal' style={{ '--i': 2 }}>
						<Tooltip
							label='Copy link'
							aria-label='Copy link'
							data-variant='icon'
							side='bottom'
							onClick={copyLink}
						>
							<LinkIcon />
						</Tooltip>
						<Tooltip
							label='Send to my phone'
							aria-label='Send to my phone'
							data-variant='icon'
							data-send
							side='bottom'
							onClick={() => void send(addon())}
						>
							<PhoneIcon />
						</Tooltip>
						<a href={installUrl(addon())} data-variant='primary'>
							<DownloadIcon />
							<span>Install</span>
						</a>
					</div>
				</div>
				<LinkFormChoice />
				<p class='addon-lede reveal' style={{ '--i': 2 }}>
					{addon().description}
				</p>
				<div class='tags reveal' style={{ '--i': 3 }}>
					<For each={tagsOf(addon())}>{(tag) => <Tag name={tag} />}</For>
				</div>
			</header>

			<div class='addon-layout'>
				<div class='addon-main reveal' style={{ '--i': 4 }}>
					<AddonBody addon={addon()} />
				</div>
				<AddonSidebar addon={addon()} />
			</div>

			<Show when={linked(addon()).length > 0}>
				<section class='related' aria-labelledby='linked'>
					<h2 id='linked'>
						{addon().kind === 'bundle' ? 'In this bundle' : 'Included in these bundles'}
					</h2>
					<div class='addon-grid'>
						<For each={linked(addon())}>
							{(other, index) => <AddonCard addon={other} index={index()} />}
						</For>
					</div>
				</section>
			</Show>

			<Show when={related(addon()).length > 0}>
				<section class='related' aria-labelledby='related'>
					<h2 id='related'>More like this</h2>
					<div class='addon-grid'>
						<For each={related(addon())}>
							{(other, index) => <AddonCard addon={other} index={index()} />}
						</For>
					</div>
				</section>
			</Show>
		</div>
	);
}
