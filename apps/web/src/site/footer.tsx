import { Link } from '@tanstack/solid-router';

import { DiscordIcon, GitHubIcon } from '~/ui/icons';

import { docLink } from './doc-link';
import { Brand } from './brand';
import { links } from './data';

/**
 * The site footer: brand, social links and link columns.
 * @returns The section.
 */
export function Footer() {
	return (
		<footer class='site-footer'>
			<div class='wrap'>
				<div class='foot-top'>
					<div class='foot-brand'>
						<Brand />
						<p>Themes, plugins and more for Discord on iPhone and Android.</p>
						<div class='foot-social'>
							<a href={links.github} aria-label='GitHub'>
								<GitHubIcon />
							</a>
							<a href={links.discord} aria-label='Discord'>
								<DiscordIcon />
							</a>
						</div>
					</div>
					<div class='foot-cols'>
						<div>
							<h3>Get Started</h3>
							<ul>
								<li>
									<Link to='/install'>Install</Link>
								</li>
								<li>
									<Link {...docLink('user', 'overview')}>User Guide</Link>
								</li>
								<li>
									<Link {...docLink('user', 'troubleshooting')}>
										Troubleshooting
									</Link>
								</li>
							</ul>
						</div>
						<div>
							<h3>Addons</h3>
							<ul>
								<li>
									<Link to='/addons/plugins'>Plugins</Link>
								</li>
								<li>
									<Link to='/addons/themes'>Themes</Link>
								</li>
								<li>
									<Link to='/addons/shaders'>Shaders</Link>
								</li>
								<li>
									<Link to='/addons/packs'>Packs</Link>
								</li>
								<li>
									<Link to='/addons/bundles'>Bundles</Link>
								</li>
							</ul>
						</div>
						<div>
							<h3>Developers</h3>
							<ul>
								<li>
									<Link {...docLink('developer', 'first-plugin')}>
										Your First Plugin
									</Link>
								</li>
								<li>
									<Link {...docLink('sdk', 'astral')}>SDK Reference</Link>
								</li>
								<li>
									<a href={links.studio}>addon studio</a>
								</li>
							</ul>
						</div>
						<div>
							<h3>Project</h3>
							<ul>
								<li>
									<a href={links.github}>Source Code</a>
								</li>
								<li>
									<a href={links.releases}>Releases</a>
								</li>
								<li>
									<a href={links.license}>AGPL-3.0 License</a>
								</li>
							</ul>
						</div>
					</div>
				</div>
				<hr class='foot-sep' />
				<div class='foot-bottom'>
					<p>© 2026 astral. All Rights Reserved.</p>
					<p>Beta</p>
				</div>
			</div>
		</footer>
	);
}
