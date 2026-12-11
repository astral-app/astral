import './install.css';

import { Link } from '@tanstack/solid-router';
import { For } from 'solid-js';

import { Tabs, TabsList, TabsPanel, TabsTab } from '~/ui';
import { ArrowRightIcon, DiscordIcon } from '~/ui/icons';
import { assets, platforms } from '~/site/data';
import { docLink } from '~/site/doc-link';

type Option = { title: string; detail: string; tag: string };
// The first option is the one most people want; the second is for jailbroken or rooted phones.
const phones: { os: 'ios' | 'android'; name: string; options: Option[] }[] = [
	{ os: 'ios', name: 'iPhone', options: platforms.ios },
	{ os: 'android', name: 'Android', options: platforms.android },
];
const guide = docLink('user', 'installation');

type PhoneArtProps = { os: 'ios' | 'android' };

/** A home screen with astral's icon beside Discord's: the app sits next to the one you have. */
function PhoneArt(props: PhoneArtProps) {
	return (
		<div class='phone-art' data-os={props.os} aria-hidden='true'>
			<div class='pa-screen'>
				<span class='pa-camera' />
				<div class='pa-apps'>
					<For each={Array.from({ length: 6 })}>{() => <i />}</For>
					<i class='pa-discord'>
						<DiscordIcon />
					</i>
					<i
						class='pa-astral'
						style={{ 'background-image': `url(${assets.iconBackground})` }}
					>
						<img src={assets.logo} alt='' />
					</i>
					<For each={Array.from({ length: 12 })}>{() => <i />}</For>
				</div>
			</div>
		</div>
	);
}

type ChooserProps = { eyebrow?: string; title: string; body: string };

/**
 * One phone at a time: switch between them, and the picture and the ways to install follow.
 * @param props The heading above the tabs.
 * @returns The heading and the tabs.
 */
export function Chooser(props: ChooserProps) {
	return (
		<>
			<div class='section-head'>
				{props.eyebrow && <p class='eyebrow'>{props.eyebrow}</p>}
				<h2>{props.title}</h2>
				<p>{props.body}</p>
			</div>
			<Tabs defaultValue='ios' class='chooser'>
				<TabsList aria-label='Phone'>
					<For each={phones}>
						{(phone) => <TabsTab value={phone.os}>{phone.name}</TabsTab>}
					</For>
				</TabsList>
				{/* Both panels share one grid cell, so the leaving one fades out under the new one instead of stacking above it. */}
				<div class='chooser-stack'>
					<For each={phones}>
						{(phone) => (
							<TabsPanel value={phone.os} class='chooser-panel' data-os={phone.os}>
								<div class='chooser-stage'>
									<PhoneArt os={phone.os} />
								</div>
								<div class='chooser-body'>
									<For each={phone.options}>
										{(option, i) => (
											<div
												class='chooser-option'
												data-main={i() === 0 ? '' : undefined}
											>
												<div class='plat-head'>
													<h3>{option.title}</h3>
													<span class='plat-tag'>
														{i() === 0 ? 'Most people' : option.tag}
													</span>
												</div>
												<p>{option.detail}</p>
											</div>
										)}
									</For>
									<Link {...guide} data-variant='primary' class='chooser-cta'>
										<span>Step-by-step guide</span>
										<ArrowRightIcon />
									</Link>
								</div>
							</TabsPanel>
						)}
					</For>
				</div>
			</Tabs>
		</>
	);
}

/**
 * The landing page's install band.
 * @returns The section.
 */
export function InstallBand() {
	return (
		<section class='install wrap'>
			<Chooser
				eyebrow='Install'
				title='Pick your phone, keep your Discord'
				body='astral is in beta and free. Choose your phone to see how.'
			/>
		</section>
	);
}
