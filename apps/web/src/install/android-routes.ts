// The ways to get astral onto an Android phone, with and without root.
import type { RouteError, SideloadRoute } from './sideload-routes';

export type AndroidSetup = 'stock' | 'xposed';

const APP_MANAGER = 'https://github.com/MuntashirAkon/AppManager/releases';
const OBTAINIUM = 'https://github.com/ImranR98/Obtainium/releases';

const BLOCKED: RouteError[] = [
	{
		shown: '“App blocked to protect your device”, from Google Play Protect',
		meaning:
			'Play Protect does not know astral, because it is not on Google Play. If you downloaded it from this page, open More details and choose Install anyway.',
	},
	{
		shown: '“Blocked by Auto Blocker”, on a Samsung phone',
		meaning:
			'Auto Blocker stops every app from outside the store. Turn it off in Settings, under Security and privacy, while you install.',
	},
];

const PATCHED_APP: SideloadRoute = {
	title: 'Install the patched app',
	detail: 'It takes the place of Discord on your phone, so the Discord you have now has to go first.',
	steps: [
		{
			title: 'Get ready to sign in again',
			body: 'Removing Discord signs you out. Make sure you know your password and can reach your two-factor codes. Your account and messages stay as they are.',
		},
		{
			title: 'Uninstall Discord',
			body: 'Also remove it from a work profile, Secure Folder or second user. Android allows only one Discord, and it refuses astral while the one from Google Play is there.',
		},
		{
			title: 'Install astral',
			body: 'astral.apks is a bundle that a file manager cannot open. Obtainium downloads it, installs it and offers new versions. Allow it to install apps when Android asks.',
			links: [{ label: 'Get Obtainium', href: OBTAINIUM }],
			source: 'obtainium',
		},
		{
			title: 'Or open the file yourself',
			body: 'Download APKS, or the smaller Slim APKS, further down this page. Open it with App Manager and choose Install.',
			links: [{ label: 'Get App Manager', href: APP_MANAGER }],
		},
		{
			title: 'Sign in',
			body: 'Open Discord and sign in. From now on, update it the same way: Google Play cannot update this app.',
		},
	],
	errors: [
		{
			shown: '“App not installed as package conflicts with an existing package”, or INSTALL_FAILED_UPDATE_INCOMPATIBLE',
			meaning:
				'Another Discord is still installed, maybe in a work profile, Secure Folder or second user. Uninstall it there too.',
		},
		{
			shown: '“App not installed as app isn’t compatible with your phone”, or INSTALL_FAILED_NO_MATCHING_ABIS',
			meaning: 'astral needs Android 9 or newer and a 64-bit ARM phone.',
		},
		{
			shown: '“There was a problem parsing the package”, or no app can open the file',
			meaning:
				'The file was opened with something that does not know .apks bundles, or the download stopped halfway. Download it again and use Obtainium or App Manager.',
		},
		...BLOCKED,
	],
};

const OPENING = PATCHED_APP.errors.filter((error) => error.shown.includes('parsing the package'));

const UPDATE: SideloadRoute = {
	title: 'Update the patched app',
	detail: 'astral is already on this phone. The new version goes over it, and you stay signed in.',
	steps: [
		{
			title: 'Check for updates in Obtainium',
			body: 'If you added astral there, open it and install the new version. If not, add it now. It updates the app you have.',
			links: [{ label: 'Get Obtainium', href: OBTAINIUM }],
			source: 'obtainium',
		},
		{
			title: 'Or open the file yourself',
			body: 'Download APKS, or the smaller Slim APKS, further down this page. Open it with App Manager and choose Install.',
			links: [{ label: 'Get App Manager', href: APP_MANAGER }],
		},
	],
	errors: [...OPENING, ...BLOCKED],
};

const MODULE: SideloadRoute = {
	title: 'Install the module',
	detail: 'For a rooted phone with Vector. The Discord from Google Play stays, and you stay signed in.',
	steps: [
		{
			title: 'Install the module',
			body: 'Add it to Obtainium, or download Module further down this page and open it.',
			links: [{ label: 'Get Obtainium', href: OBTAINIUM }],
			source: 'obtainium-module',
		},
		{
			title: 'Turn it on for Discord',
			body: 'In Vector, open Modules, turn on astral and choose Discord as its scope.',
		},
		{
			title: 'Restart Discord',
			body: 'Force stop Discord in Android’s settings, then open it.',
		},
	],
	errors: [
		{
			shown: '“App not installed as package conflicts with an existing package” while updating the module',
			meaning:
				'Older versions of the module were each signed with their own key. Uninstall the old module once, install the new one and turn it on in Vector again. Later versions update in place.',
		},
		...BLOCKED,
	],
};

/**
 * How to update the patched app that a browser found on this phone.
 * @param discord The version of Discord inside it, or an empty text.
 * @returns The route.
 */
export function updateRoute(discord: string): SideloadRoute {
	return discord
		? {
				...UPDATE,
				detail: `Discord ${discord} with astral is on this phone. The new version goes over it, and you stay signed in.`,
			}
		: UPDATE;
}

/** The way to install for each kind of phone. */
export const androidRoutes: Record<AndroidSetup, SideloadRoute> = {
	stock: PATCHED_APP,
	xposed: MODULE,
};
