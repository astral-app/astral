// A plugin's permissions in plain words, each with an icon, for people who have never read a manifest.
import type { JSX } from '@solidjs/web';

import {
	BellIcon,
	BoxIcon,
	BrushIcon,
	ChatIcon,
	ClipboardIcon,
	ClockIcon,
	CodeIcon,
	DownloadIcon,
	EyeIcon,
	GlobeIcon,
	HandIcon,
	ImageIcon,
	KeyboardIcon,
	LinkIcon,
	LockIcon,
	MoonIcon,
	PhoneIcon,
	ServerIcon,
	ShieldIcon,
	SpeakerIcon,
	UserIcon,
	UsersIcon,
} from '~/ui/icons';

type Icon = (props: JSX.SvgSVGAttributes<SVGSVGElement>) => JSX.Element;

/** Short, everyday wording; the app's own longer description stays as the row's tooltip. */
const words: Record<string, [Icon, string]> = {
	network: [GlobeIcon, 'Connects to the internet'],
	'net.discord': [GlobeIcon, "Sees Discord's traffic, never your login"],
	'discord.api': [ServerIcon, 'Talks to Discord for you'],
	'discord.messages': [ChatIcon, 'Sees messages'],
	'discord.messages.content': [EyeIcon, 'Reads message text'],
	'discord.messages.send': [ChatIcon, 'Sends messages as you'],
	'messages.local': [ChatIcon, 'Shows messages only you see'],
	'messages.display': [ChatIcon, 'Changes how messages read'],
	'events.messages': [ChatIcon, 'Notices new messages'],
	'events.messages.filter': [EyeIcon, 'Can hide incoming messages'],
	'events.gateway': [ClockIcon, 'Follows live Discord activity'],
	'gateway.send': [ServerIcon, 'Sends live updates to Discord'],
	'events.lifecycle': [PhoneIcon, 'Notices when the app opens or closes'],
	'discord.guilds': [ServerIcon, 'Sees your servers'],
	'discord.members': [UsersIcon, 'Sees server members'],
	'discord.permissions': [ShieldIcon, 'Checks server permissions'],
	'discord.users': [UserIcon, 'Sees profiles'],
	'discord.accounts': [UsersIcon, 'Sees the accounts in your account switcher'],
	'discord.relationships': [UsersIcon, 'Sees your friends list'],
	'discord.settings': [ShieldIcon, 'Reads your Discord settings'],
	storage: [BoxIcon, 'Saves its own data on this phone'],
	secrets: [LockIcon, 'Keeps a login safe on this phone'],
	'ui.text': [BrushIcon, 'Restyles message text'],
	'ui.images': [ImageIcon, 'Swaps images Discord shows'],
	'ui.patch': [BrushIcon, 'Restyles parts of Discord'],
	'ui.insert': [BrushIcon, 'Adds buttons and text to Discord'],
	'ui.dialogs': [ChatIcon, 'Shows pop-ups'],
	'ui.toasts': [BellIcon, 'Shows short notices'],
	'ui.notifications': [BellIcon, 'Sends notifications'],
	'ui.message_actions': [HandIcon, 'Adds to the message menu'],
	'ui.message_background': [BrushIcon, 'Colours message backgrounds'],
	'ui.composer': [KeyboardIcon, 'Reads and edits what you type'],
	commands: [CodeIcon, 'Adds slash commands'],
	'ui.clipboard': [ClipboardIcon, 'Uses your clipboard'],
	'ui.navigate': [LinkIcon, 'Opens links and channels'],
	'ui.press': [HandIcon, 'Taps buttons for you'],
	'ui.haptics': [PhoneIcon, 'Vibrates your phone'],
	'ui.web_auth': [LockIcon, 'Signs in to websites'],
	'web.inject': [GlobeIcon, 'Changes web pages inside Discord'],
	'media.save': [DownloadIcon, 'Saves photos and videos'],
	'media.picker': [ImageIcon, 'Sees media you pick'],
	'media.offer': [ImageIcon, 'Offers media to share'],
	'files.read': [BoxIcon, 'Opens files you choose'],
	audio: [SpeakerIcon, 'Plays sounds'],
	background: [MoonIcon, 'Keeps running in the background'],
};

/**
 * A permission in plain words, with its icon.
 * @param key The permission key.
 * @param fallback The text to show for a key without its own words.
 * @returns The icon and the words.
 */
export function permissionWords(key: string, fallback: string): [Icon, string] {
	return words[key] ?? [ShieldIcon, fallback];
}
