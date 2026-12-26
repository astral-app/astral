import '~/landing/install.css';
import './install-page.css';

import { For, Show, createSignal, onSettled, type Accessor } from 'solid-js';
import { release as builtRelease } from 'virtual:astral-release';
import { Link } from '@tanstack/solid-router';

import { BookIcon, DownloadIcon, ExternalIcon, PhoneIcon } from '~/ui/icons';
import { Chooser } from '~/landing/install';
import { CopyButton } from '~/docs/blocks';
import { docLink } from '~/site/doc-link';
import { links } from '~/site/data';

import { type Package, type Platform, type Source, installPlatforms } from './packages';
import { type Release, fetchLatestRelease, formatSize } from './release';
import { ManagersButton } from './managers';
import { AppCheckCard } from './app-check-card';
import { SideloadGuide } from './sideload-guide';
import { AndroidGuide } from './android-guide';

type SourceFieldProps = { source: Source };
type PlatformBlockProps = { platform: Platform; release: Accessor<Release | null> };
type PackageCardProps = { pkg: Package; release: Accessor<Release | null> };

const guide = docLink('user', 'installation');

const after = [
	{ title: 'Open Discord', body: 'astral loads with it.' },
	{ title: 'Open Settings', body: 'Scroll to the astral category.' },
	{ title: 'Visit the marketplace', body: 'Install your first addon.' },
];

/** A source URL in a monospace field, with a button that copies it. */
function SourceField(props: SourceFieldProps) {
	return (
		<div class='src'>
			<p class='src-label'>{props.source.label}</p>
			<div class='copy-field'>
				<code>{props.source.value}</code>
				<CopyButton
					text={() => props.source.value}
					label={`Copy the ${props.source.label}`}
				/>
			</div>
			<p class='src-detail'>{props.source.detail}</p>
		</div>
	);
}

/** A package: what it is, then a button per file that downloads it straight from the newest release. */
function PackageCard(props: PackageCardProps) {
	return (
		<div class='pkg'>
			<div class='plat-head'>
				<h4>{props.pkg.title}</h4>
				<span class='plat-tag'>{props.pkg.tag}</span>
			</div>
			<code>{props.pkg.file}</code>
			<p>{props.pkg.detail}</p>
			<div class='pkg-dls'>
				<Show
					when={props.release()}
					fallback={
						<a class='pkg-get' href={links.releases}>
							<DownloadIcon />
							GitHub Releases
						</a>
					}
				>
					{(release) => (
						<For each={props.pkg.downloads}>
							{(download) => (
								<Show when={release().files[download.kind]}>
									{(file) => (
										<a
											class='pkg-dl'
											href={file().url}
											data-variant='secondary'
											data-size='sm'
										>
											<DownloadIcon />
											<span>{download.label}</span>
											<small>{formatSize(file().size)}</small>
										</a>
									)}
								</Show>
							)}
						</For>
					)}
				</Show>
				<Show when={props.pkg.managers}>
					{(managers) => <ManagersButton managers={managers()} />}
				</Show>
			</div>
		</div>
	);
}

/** One platform's packages under a large heading, then the sources that keep them updated. */
function PlatformBlock(props: PlatformBlockProps) {
	return (
		<section class='plat' aria-labelledby={`plat-${props.platform.os}`}>
			<div class='plat-title'>
				<span class='plat-icon'>
					<PhoneIcon />
				</span>
				<div>
					<h3 id={`plat-${props.platform.os}`}>{props.platform.name}</h3>
					<p>{props.platform.detail}</p>
				</div>
			</div>
			<div class='pkgs'>
				<For each={props.platform.packages}>
					{(pkg) => <PackageCard pkg={pkg} release={props.release} />}
				</For>
			</div>
			<Show when={props.platform.sources.length > 0}>
				<div class='srcs'>
					<For each={props.platform.sources}>
						{(source) => <SourceField source={source} />}
					</For>
				</div>
			</Show>
		</section>
	);
}

/**
 * The install page: pick a phone first, then every package and source for those who know what they want.
 * @returns The page.
 */
export function InstallPage() {
	const [release, setRelease] = createSignal(builtRelease);

	// The build's snapshot links real files at once; a newer release published since replaces it.
	onSettled(() => {
		void fetchLatestRelease().then((latest) => {
			if (latest) {
				setRelease(latest);
			}
		});
	});

	return (
		<div class='install-page wrap'>
			<header class='install-hero'>
				<div class='install-hero-text'>
					<div class='install-hero-title'>
						<h1>Install</h1>
						<span class='plat-tag'>Beta</span>
					</div>
					<p>Discord with astral, for iOS and Android. Free.</p>
				</div>
				<div class='install-hero-actions'>
					<Link {...guide} data-variant='secondary' data-size='sm'>
						<BookIcon />
						<span>Installation guide</span>
					</Link>
					<a href={links.releases} data-variant='ghost' data-size='sm'>
						<span>All releases</span>
						<ExternalIcon />
					</a>
				</div>
			</header>

			<section class='install'>
				<Chooser
					title='Find your package'
					body='Choose your phone. Most people want the first option.'
				/>
			</section>

			<SideloadGuide />
			<AppCheckCard />
			<AndroidGuide />

			{/* Splits the guided path from the full list, so a newcomer stops at the chooser. */}
			<div role='separator' class='install-split'>
				<span>Or pick a package</span>
			</div>

			<div class='plats'>
				<For each={installPlatforms}>
					{(platform) => <PlatformBlock platform={platform} release={release} />}
				</For>
			</div>

			<section class='after' aria-labelledby='after-heading'>
				<h2 id='after-heading'>After installing</h2>
				<ol>
					<For each={after}>
						{(step) => (
							<li>
								<h3>{step.title}</h3>
								<p>{step.body}</p>
							</li>
						)}
					</For>
				</ol>
			</section>

			<p class='install-foot'>
				Stuck? See the <Link {...guide}>installation guide</Link>. Every package is on{' '}
				<a href={links.releases}>GitHub Releases</a>.
			</p>
		</div>
	);
}
