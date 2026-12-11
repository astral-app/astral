import { Link } from '@tanstack/solid-router';
import { For } from 'solid-js';

import { BookIcon, DownloadIcon, GitHubIcon, GridIcon, HomeIcon } from '~/ui/icons';
import { SlidingNav } from '~/ui/sliding-nav';

import { type NavEntry, NavDrawer } from './nav-drawer';
import { Brand } from './brand';
import { links } from './data';

const nav: NavEntry[] = [
	{ link: { to: '/' }, label: 'Home', exact: true, icon: () => <HomeIcon /> },
	{ link: { to: '/addons' }, label: 'Addons', exact: false, icon: () => <GridIcon /> },
	{ link: { to: '/install' }, label: 'Install', exact: true, icon: () => <DownloadIcon /> },
	{ link: { to: '/docs' }, label: 'Docs', exact: false, icon: () => <BookIcon /> },
];

/**
 * The site header: brand, main nav and the phone menu.
 * @returns The section.
 */
export function Header() {
	return (
		<header class='site-header'>
			<div class='site-header-inner'>
				<Brand />
				<SlidingNav class='nav-seg' aria-label='Main'>
					<For each={nav}>
						{(item) => (
							<Link
								{...item.link}
								class='nav-item'
								activeOptions={{ exact: item.exact }}
								activeProps={{ 'aria-current': 'page' }}
							>
								{item.label}
							</Link>
						)}
					</For>
				</SlidingNav>
				<div class='nav-actions'>
					<a class='nav-gh' href={links.github} data-variant='primary' data-size='sm'>
						<GitHubIcon />
						<span>GitHub</span>
					</a>
					<NavDrawer items={nav} />
				</div>
			</div>
		</header>
	);
}
