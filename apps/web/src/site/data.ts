import marketplaceShotSmall from '../../../../docs/assets/screenshots/marketplace-320.webp';
import settingsShotSmall from '../../../../docs/assets/screenshots/settings-320.webp';
import pluginsShotSmall from '../../../../docs/assets/screenshots/plugins-320.webp';
// Facts the site shows.
import marketplaceShot from '../../../../docs/assets/screenshots/marketplace.webp';
import settingsShot from '../../../../docs/assets/screenshots/settings.webp';
import pluginsShot from '../../../../docs/assets/screenshots/plugins.webp';
import iconBackground from '../../../../packages/assets/background.svg';
import logo from '../../../../packages/assets/logo.svg';

export const links = {
	github: 'https://github.com/astral-app/astral',
	releases: 'https://github.com/astral-app/astral/releases',
	discord: 'https://discord.astral.llc',
	studio: '/studio',
	altstore: {
		daily: 'https://astral.llc/repo/app-repo-daily.json',
		dailySlim: 'https://astral.llc/repo/app-repo-daily-slim.json',
		every: 'https://astral.llc/app-repo.json',
		everySlim: 'https://astral.llc/repo/app-repo-slim.json',
	},
	apt: 'https://astral.llc/repo/',
	license: 'https://github.com/astral-app/astral/blob/main/LICENSE',
};

// Counted from the catalog, so the site never drifts from what astral ships.
export { pluginCount } from 'virtual:astral-addons/count';

// Each screenshot at 320px and 640px wide, so a phone-sized slot fetches the small one.
const shot = (small: string, large: string) => ({
	src: large,
	srcset: `${small} 320w, ${large} 640w`,
});

export const assets = {
	logo,
	iconBackground,
	marketplaceShot: shot(marketplaceShotSmall, marketplaceShot),
	pluginsShot: shot(pluginsShotSmall, pluginsShot),
	settingsShot: shot(settingsShotSmall, settingsShot),
};

export const platforms = {
	ios: [
		{
			title: 'Sideloaded',
			detail: 'Installs next to your normal Discord app.',
			tag: 'No jailbreak',
		},
		{
			title: 'Jailbroken',
			detail: 'For jailbroken iPhones, rootless or roothide.',
			tag: '.deb',
		},
	],
	android: [
		{
			title: 'Without root',
			detail: 'A ready-made Discord app with astral built in.',
			tag: 'No root',
		},
		{
			title: 'With Xposed',
			detail: 'A module for rooted phones running Vector.',
			tag: 'Module',
		},
	],
};
