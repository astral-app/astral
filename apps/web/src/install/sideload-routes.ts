// The ways to get astral onto an iPhone without a jailbreak, one for each set of answers.

export type Tool = 'altstore' | 'feather' | 'iloader' | 'sideinstaller';
/** Each tool's current version, or null when its releases couldn't be read. */
export type ToolVersions = Record<Tool, string | null>;
export type Answers = {
	ios: 'newest' | 'supported' | 'older';
	computer: 'desktop' | 'linux' | 'none';
	certificate: 'yes' | 'no';
};
export type RouteLink = { label: string; href: string };
/** The apps a step can add astral to with one button. */
export type StepSource = 'altstore' | 'feather' | 'sidestore' | 'obtainium' | 'obtainium-module';
export type RouteStep = { title: string; body: string; links?: RouteLink[]; source?: StepSource };
export type RouteError = { shown: string; meaning: string; link?: RouteLink };
export type SideloadRoute = {
	tool?: Tool;
	title: string;
	detail: string;
	steps: RouteStep[];
	errors: RouteError[];
};

const ALTSTORE_HELP = 'https://faq.altstore.io/altstore-classic';
const ILOADER = 'https://github.com/nab138/iloader';
const SIDEINSTALLER = 'https://github.com/FrizzleM/SideInstaller';

export const TOOL_NAMES: Record<Tool, string> = {
	altstore: 'AltStore',
	feather: 'Feather',
	iloader: 'iloader',
	sideinstaller: 'SideInstaller',
};

const TRUST: RouteStep = {
	title: 'Trust it on the iPhone',
	body: 'In Settings, open General, then VPN & Device Management, and trust your Apple Account. Then turn on Developer Mode in Privacy & Security.',
};

const BANNED: RouteError = {
	shown: '0xe8008024, or “the provisioning profile is banned”',
	meaning:
		'Apple refuses apps signed with your Apple Account on this iPhone. Installing astral or the tool again does not help. Some people got past it with a second Apple Account.',
	link: { label: 'What is known', href: `${ILOADER}/issues/653` },
};

const APP_ID_LIMIT: RouteError = {
	shown: '“You may only register 10 App IDs every 7 days”',
	meaning:
		'A limit on free Apple Accounts. astral uses five: one for the app and one for each of its four extensions. Wait until the oldest App ID expires.',
};

const ALTSTORE_ERRORS: RouteError[] = [
	{
		shown: '503, 415 or -80046 while installing or refreshing',
		meaning: 'An AltStore problem, not astral. Update AltStore to 2.3.4 or newer.',
	},
	{
		shown: '“A Mac with macOS version 10.13 or later is required” while signing in',
		meaning: 'An AltStore sign-in problem. Version 2.3.4 fixes it.',
	},
	BANNED,
	APP_ID_LIMIT,
];

const ADD_TO_ALTSTORE: RouteStep = {
	title: 'Install astral',
	body: 'Add the astral source, open astral in it and install.',
	source: 'altstore',
};

const OUTDATED: SideloadRoute = {
	title: 'Update iOS first',
	detail: 'astral runs inside Discord, and Discord needs iOS 18 or newer.',
	steps: [
		{
			title: 'Look for an update',
			body: 'In Settings, open General, then Software Update. If iOS 18 or newer is not offered, this iPhone cannot run astral.',
		},
	],
	errors: [],
};

const CERTIFICATE: SideloadRoute = {
	tool: 'feather',
	title: 'Sign it with your certificate',
	detail: 'Feather signs apps on the iPhone, and they last as long as the certificate does.',
	steps: [
		{
			title: 'Get Feather',
			body: 'Feather has to be signed with your certificate too. The service you got the certificate from usually installs it for you.',
			links: [{ label: 'Feather', href: 'https://github.com/claration/Feather/releases' }],
		},
		{
			title: 'Add your certificate',
			body: 'In Feather’s settings, import the .p12 file, its password and the provisioning profile.',
		},
		{
			title: 'Give it an ID of its own',
			body: 'If you want to keep the App Store’s Discord, change the Identifier while signing, for example to com.example.astral. It has to fit your provisioning profile. Use the same ID for every update.',
		},
		{
			title: 'Install astral',
			body: 'Add the astral source, open astral in it, then sign and install.',
			source: 'feather',
		},
	],
	errors: [
		{
			shown: 'iOS will not install it while Discord is installed',
			meaning:
				'Feather keeps Discord’s own ID unless you change it, and an app signed by someone else cannot replace the App Store’s Discord. Change the Identifier, or delete Discord first, which signs you out.',
		},
		{
			shown: 'An update appears as a second app',
			meaning:
				'It was signed with another ID. Sign it again with the first one, which astral shows under Settings, Updates when a new version is out.',
		},
		{
			shown: '“Unable to Verify App”, or the integrity could not be verified',
			meaning:
				'The certificate was revoked or does not cover this iPhone. Ask the service it came from. Installing astral again does not help.',
		},
	],
};

const WITH_COMPUTER: SideloadRoute = {
	tool: 'altstore',
	title: 'Use AltStore with your computer',
	detail: 'AltServer on the computer puts AltStore on the iPhone. AltStore then installs astral and renews it every 7 days.',
	steps: [
		{
			title: 'Install AltStore',
			body: 'Install AltServer on the computer, connect the iPhone by cable and choose Install AltStore. A free Apple Account is enough.',
			links: [
				{ label: 'On a Mac', href: `${ALTSTORE_HELP}/how-to-install-altstore-macos` },
				{ label: 'On Windows', href: `${ALTSTORE_HELP}/how-to-install-altstore-windows` },
			],
		},
		TRUST,
		ADD_TO_ALTSTORE,
		{
			title: 'Keep it renewed',
			body: 'Leave AltServer running on the same Wi-Fi, or set up Remote AltServer in AltStore’s settings to renew without the computer.',
			links: [{ label: 'Remote AltServer', href: `${ALTSTORE_HELP}/remote-altservers` }],
		},
	],
	errors: ALTSTORE_ERRORS,
};

const WITHOUT_COMPUTER: SideloadRoute = {
	tool: 'altstore',
	title: 'Use AltStore’s Remote AltServer',
	detail: 'Since version 2.3, AltStore installs and renews apps over Wi-Fi without a computer of yours.',
	steps: [
		{
			title: 'Get AltStore Classic',
			body: 'In the EU, Japan and Brazil, look for it in AltStore PAL, which needs no computer. Elsewhere, borrow a Mac or Windows PC once to install it.',
			links: [{ label: 'AltStore', href: 'https://altstore.io' }],
		},
		{
			title: 'Set up Remote AltServer',
			body: 'In AltStore’s settings, tap Set up Remote AltServer and follow it. It needs a computer once to pair the iPhone, and the LocalDevVPN app. That app left the App Store in December 2026, so without it, keep renewing through AltServer on a computer.',
			links: [{ label: 'AltStore’s guide', href: `${ALTSTORE_HELP}/remote-altservers` }],
		},
		{
			...ADD_TO_ALTSTORE,
			body: 'Stay on Wi-Fi with LocalDevVPN connected. Add the astral source, open astral in it and install.',
		},
	],
	errors: [
		{
			shown: '“AltStore couldn’t reach remote AltServer”',
			meaning:
				'Connect to Wi-Fi, not mobile data, and turn on LocalDevVPN. If the server is unavailable, choose another one in AltStore’s settings.',
		},
		...ALTSTORE_ERRORS,
	],
};

const ONLY_THE_PHONE: SideloadRoute = {
	tool: 'sideinstaller',
	title: 'Use SideInstaller on the iPhone',
	detail: 'From iOS 27, an iPhone can pair with itself, so no computer is needed. SideInstaller sets up SideStore, which installs astral and renews it.',
	steps: [
		{
			title: 'Get the two helper apps',
			body: 'Install a-Shell mini and WireGuard from the App Store, stay on Wi-Fi, and turn on the Loopback tunnel in WireGuard as the guide shows.',
			links: [
				{ label: 'a-Shell mini', href: 'https://apps.apple.com/app/id1543537943' },
				{ label: 'WireGuard', href: 'https://apps.apple.com/app/id1441195209' },
			],
		},
		{
			title: 'Install SideInstaller',
			body: 'Follow “How to use it” in the official guide. It asks for your Apple Account, so use a second one if you can. Only trust this repository and sideinstaller.net. sideinstaller.com is a fake. Skip the shared company certificates listed there.',
			links: [{ label: 'Official guide', href: `${SIDEINSTALLER}#how-to-use-it` }],
		},
		{
			title: 'Install SideStore',
			body: 'Open SideInstaller, sign in and tap Install SideStore. Keep Loopback on.',
		},
		{
			title: 'Install astral',
			body: 'Add the astral source, open astral in it and install.',
			source: 'sidestore',
		},
		{
			title: 'Keep it renewed',
			body: 'Open SideStore at least once a week on Wi-Fi with Loopback on. For that, turn on EMProxy (WireGuard) Server in SideStore’s settings.',
		},
	],
	errors: [
		{
			shown: '“Pair with siboot” is missing in Settings',
			meaning:
				'It only shows at the bottom of the Developer Mode page while siboot waits to pair, and only from iOS 27. Tap Start pairing first and leave its small window open.',
		},
		{
			shown: 'It cannot connect to this iPhone',
			meaning:
				'Join Wi-Fi, not mobile data, and turn on Loopback in WireGuard. iOS runs one VPN at a time.',
		},
		BANNED,
		APP_ID_LIMIT,
	],
};

const WITH_LINUX: SideloadRoute = {
	tool: 'iloader',
	title: 'Use iloader on Linux',
	detail: 'AltServer has no Linux version. iloader signs astral with a free Apple Account and installs it by cable.',
	steps: [
		{
			title: 'Install iloader',
			body: 'Install usbmuxd from your package manager, then iloader.',
			links: [{ label: 'iloader', href: `${ILOADER}/releases` }],
		},
		{
			title: 'Install astral',
			body: 'Download the sideload IPA below. Connect the iPhone, sign in to iloader, choose Import IPA and pick the file.',
		},
		TRUST,
		{
			title: 'Install it again within 7 days',
			body: 'Apps signed with a free Apple Account expire after a week. Import a newer IPA over it before then.',
		},
	],
	errors: [
		{
			shown: 'SideStore cannot sign in',
			meaning:
				'iloader also offers SideStore. Sign-in is broken in SideStore 0.6.4 and older, so import astral’s IPA instead.',
		},
		BANNED,
		APP_ID_LIMIT,
	],
};

const BY_COMPUTER: Record<Answers['computer'], SideloadRoute> = {
	desktop: WITH_COMPUTER,
	linux: WITH_LINUX,
	none: WITHOUT_COMPUTER,
};

/**
 * Picks the one way to install that fits a visitor.
 * @param answers What the visitor said about the iPhone, a computer and a certificate.
 * @returns The route.
 */
export function sideloadRoute(answers: Answers): SideloadRoute {
	if (answers.ios === 'older') {
		return OUTDATED;
	}

	if (answers.certificate === 'yes') {
		return CERTIFICATE;
	}

	return answers.ios === 'newest' && answers.computer === 'none'
		? ONLY_THE_PHONE
		: BY_COMPUTER[answers.computer];
}
