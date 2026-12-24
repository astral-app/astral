import type { JSX } from '@solidjs/web';

export type IconProps = JSX.SvgSVGAttributes<SVGSVGElement>;
/** Any icon here, for props that take one. */
export type Icon = (props: IconProps) => JSX.Element;

// paths is a function so every icon instance gets its own nodes.
const icon = (paths: () => JSX.Element) => (props: IconProps) => (
	<svg
		viewBox='0 0 24 24'
		fill='none'
		stroke='currentColor'
		stroke-width='2'
		stroke-linecap='round'
		stroke-linejoin='round'
		aria-hidden='true'
		{...props}
	>
		{paths()}
	</svg>
);

export const XIcon = icon(() => (
	<>
		<path d='M18 6 6 18' />
		<path d='m6 6 12 12' />
	</>
));
export const SearchIcon = icon(() => (
	<>
		<circle cx='11' cy='11' r='7' />
		<path d='m20 20-3.5-3.5' />
	</>
));
export const DownloadIcon = icon(() => (
	<>
		<path d='M12 4v11' />
		<path d='m7 10 5 5 5-5' />
		<path d='M5 20h14' />
	</>
));
export const SparkleIcon = icon(() => (
	<path d='M12 3c.6 4.2 2.8 6.4 7 7-4.2.6-6.4 2.8-7 7-.6-4.2-2.8-6.4-7-7 4.2-.6 6.4-2.8 7-7Z' />
));
export const PlugIcon = icon(() => (
	<>
		<path d='M9 3v5' />
		<path d='M15 3v5' />
		<path d='M6 8h12v3a6 6 0 0 1-12 0Z' />
		<path d='M12 17v4' />
	</>
));
export const PaletteIcon = icon(() => (
	<>
		<path d='M12 3a9 9 0 1 0 0 18c1.1 0 1.5-.8 1.5-1.6 0-1.2-1-1.6-1-2.6 0-.9.7-1.3 1.6-1.3H16a5 5 0 0 0 5-5c0-4.1-4-7.5-9-7.5Z' />
		<circle cx='7.5' cy='11' r='1' />
		<circle cx='10' cy='7' r='1' />
		<circle cx='15' cy='7.5' r='1' />
	</>
));
export const FontIcon = icon(() => (
	<>
		<path d='M4 7V4h16v3' />
		<path d='M9 20h6' />
		<path d='M12 4v16' />
	</>
));
export const PlusIcon = icon(() => (
	<>
		<path d='M12 5v14' />
		<path d='M5 12h14' />
	</>
));
export const SmileIcon = icon(() => (
	<>
		<circle cx='12' cy='12' r='9' />
		<path d='M8.5 14.5a4.5 4.5 0 0 0 7 0' />
		<path d='M9 9.5h.01' />
		<path d='M15 9.5h.01' />
	</>
));
export const HomeIcon = icon(() => (
	<>
		<path d='M4 10.5 12 4l8 6.5V19a1 1 0 0 1-1 1h-4.5v-5.5h-5V20H5a1 1 0 0 1-1-1Z' />
	</>
));
export const GridIcon = icon(() => (
	<>
		<rect x='4' y='4' width='6.5' height='6.5' rx='2' />
		<rect x='13.5' y='4' width='6.5' height='6.5' rx='2' />
		<rect x='4' y='13.5' width='6.5' height='6.5' rx='2' />
		<rect x='13.5' y='13.5' width='6.5' height='6.5' rx='2' />
	</>
));
export const DotsIcon = icon(() => (
	<>
		<circle cx='5' cy='12' r='1' />
		<circle cx='12' cy='12' r='1' />
		<circle cx='19' cy='12' r='1' />
	</>
));
export const ArrowRightIcon = icon(() => (
	<>
		<path d='M5 12h14' />
		<path d='m13 6 6 6-6 6' />
	</>
));
export const ChevronRightIcon = icon(() => <path d='m9 6 6 6-6 6' />);
export const ChevronLeftIcon = icon(() => <path d='m15 6-6 6 6 6' />);
export const CopyIcon = icon(() => (
	<>
		<rect x='8' y='8' width='12' height='12' rx='3' />
		<path d='M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2' />
	</>
));
export const CheckIcon = icon(() => <path d='m5 12.5 4.5 4.5L19 7' />);
export const MenuIcon = icon(() => (
	<>
		<path d='M4 7h16' />
		<path d='M4 12h16' />
		<path d='M4 17h16' />
	</>
));
export const ShieldIcon = icon(() => (
	<>
		<path d='M12 3 5 6v5c0 4.5 3 8.3 7 10 4-1.7 7-5.5 7-10V6Z' />
		<path d='m9 12 2 2 4-4' />
	</>
));
export const LayersIcon = icon(() => (
	<>
		<path d='m12 3 9 5-9 5-9-5Z' />
		<path d='m3 13 9 5 9-5' />
	</>
));
export const CodeIcon = icon(() => (
	<>
		<path d='m8 7-5 5 5 5' />
		<path d='m16 7 5 5-5 5' />
	</>
));
export const PhoneIcon = icon(() => (
	<>
		<rect x='6' y='2.5' width='12' height='19' rx='3' />
		<path d='M11 18.5h2' />
	</>
));
export const BookIcon = icon(() => (
	<>
		<path d='M4 5.5A2.5 2.5 0 0 1 6.5 3H20v15H6.5A2.5 2.5 0 0 0 4 20.5Z' />
		<path d='M4 20.5A2.5 2.5 0 0 0 6.5 23H20v-5' />
	</>
));
export const InfoIcon = icon(() => (
	<>
		<circle cx='12' cy='12' r='9' />
		<path d='M12 11v5' />
		<path d='M12 7.5h.01' />
	</>
));
export const AlertIcon = icon(() => (
	<>
		<path d='M10.3 3.9 2.6 17.5A2 2 0 0 0 4.3 20.5h15.4a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0Z' />
		<path d='M12 9v4' />
		<path d='M12 16.5h.01' />
	</>
));
export const TocIcon = icon(() => (
	<>
		<path d='M4 6h16' />
		<path d='M8 12h12' />
		<path d='M8 18h12' />
	</>
));

/**
 * GitHub's mark; brand glyphs are filled, not stroked.
 * @param props The svg's attributes.
 * @returns The icon.
 */
export const GitHubIcon = (props: IconProps) => (
	<svg viewBox='0 0 24 24' fill='currentColor' aria-hidden='true' {...props}>
		<path d='M12 2a10 10 0 0 0-3.2 19.5c.5.1.7-.2.7-.5v-1.7c-2.8.6-3.4-1.3-3.4-1.3-.5-1.1-1.1-1.5-1.1-1.5-.9-.6.1-.6.1-.6 1 .1 1.5 1 1.5 1 .9 1.6 2.4 1.1 2.9.9.1-.7.4-1.1.6-1.4-2.2-.3-4.6-1.1-4.6-5 0-1.1.4-2 1-2.7-.1-.3-.4-1.3.1-2.7 0 0 .8-.3 2.8 1a9.6 9.6 0 0 1 5 0c1.9-1.3 2.8-1 2.8-1 .5 1.4.2 2.4.1 2.7.6.7 1 1.6 1 2.7 0 3.9-2.4 4.7-4.6 5 .4.3.7.9.7 1.9V21c0 .3.2.6.7.5A10 10 0 0 0 12 2Z' />
	</svg>
);
/**
 * Discord's mark.
 * @param props The svg's attributes.
 * @returns The icon.
 */
export const DiscordIcon = (props: IconProps) => (
	<svg viewBox='0 0 24 24' fill='currentColor' aria-hidden='true' {...props}>
		<path d='M19.3 5.3A17 17 0 0 0 15 4l-.5 1a15.7 15.7 0 0 0-5 0L9 4a17 17 0 0 0-4.3 1.3C2 9.4 1.2 13.3 1.6 17.2a17.2 17.2 0 0 0 5.2 2.6l1.1-1.8a11 11 0 0 1-1.8-.9l.4-.3a12.2 12.2 0 0 0 11 0l.4.3a11 11 0 0 1-1.8.9l1.1 1.8a17.1 17.1 0 0 0 5.2-2.6c.5-4.5-.8-8.4-3.1-11.9ZM8.5 14.8c-1 0-1.9-1-1.9-2.1s.8-2.1 1.9-2.1 1.9 1 1.9 2.1-.8 2.1-1.9 2.1Zm7 0c-1 0-1.9-1-1.9-2.1s.8-2.1 1.9-2.1 1.9 1 1.9 2.1-.8 2.1-1.9 2.1Z' />
	</svg>
);

export const MoonIcon = icon(() => <path d='M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5Z' />);
export const SnowflakeIcon = icon(() => (
	<>
		<path d='M12 3v18M4.2 7.5l15.6 9M19.8 7.5l-15.6 9' />
		<path d='m9.5 4.5 2.5 2 2.5-2M9.5 19.5l2.5-2 2.5 2' />
	</>
));
export const SortIcon = icon(() => (
	<>
		<path d='m7 15 5 5 5-5' />
		<path d='m7 9 5-5 5 5' />
	</>
));
export const ExternalIcon = icon(() => (
	<>
		<path d='M14 4h6v6' />
		<path d='M20 4 11 13' />
		<path d='M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5' />
	</>
));
export const LinkIcon = icon(() => (
	<>
		<path d='M10 14a4.5 4.5 0 0 0 6.4 0l3-3a4.5 4.5 0 0 0-6.4-6.4l-1 1' />
		<path d='M14 10a4.5 4.5 0 0 0-6.4 0l-3 3a4.5 4.5 0 0 0 6.4 6.4l1-1' />
	</>
));
export const CommitIcon = icon(() => (
	<>
		<circle cx='12' cy='12' r='3.5' />
		<path d='M3 12h5.5' />
		<path d='M15.5 12H21' />
	</>
));
export const SlidersIcon = icon(() => (
	<>
		<path d='M4 7h10' />
		<path d='M18 7h2' />
		<circle cx='16' cy='7' r='2' />
		<path d='M4 17h2' />
		<path d='M10 17h10' />
		<circle cx='8' cy='17' r='2' />
	</>
));
export const FilterIcon = icon(() => (
	<>
		<path d='M4 6h16' />
		<path d='M7 12h10' />
		<path d='M10 18h4' />
	</>
));
export const TagIcon = icon(() => (
	<>
		<path d='M3 12V4a1 1 0 0 1 1-1h8l9 9-9 9-9-9Z' />
		<circle cx='8' cy='8' r='1.5' />
	</>
));
export const UserIcon = icon(() => (
	<>
		<circle cx='12' cy='8' r='4' />
		<path d='M4 21a8 8 0 0 1 16 0' />
	</>
));
export const ClockIcon = icon(() => (
	<>
		<circle cx='12' cy='12' r='9' />
		<path d='M12 7v5l3 2' />
	</>
));
export const GlobeIcon = icon(() => (
	<>
		<circle cx='12' cy='12' r='9' />
		<path d='M3 12h18' />
		<path d='M12 3a14 14 0 0 1 0 18 14 14 0 0 1 0-18Z' />
	</>
));
export const ChatIcon = icon(() => (
	<path d='M20 12a8 8 0 0 1-11.6 7.1L4 20l1-4.1A8 8 0 1 1 20 12Z' />
));
export const UsersIcon = icon(() => (
	<>
		<circle cx='9' cy='8' r='3.5' />
		<path d='M2.5 20a6.5 6.5 0 0 1 13 0' />
		<path d='M16 4.5a3.5 3.5 0 0 1 0 7' />
		<path d='M18 14.5a6.5 6.5 0 0 1 3.5 5.5' />
	</>
));
export const BellIcon = icon(() => (
	<>
		<path d='M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15Z' />
		<path d='M10 21h4' />
	</>
));
export const ImageIcon = icon(() => (
	<>
		<rect x='3' y='4' width='18' height='16' rx='3' />
		<circle cx='9' cy='10' r='1.5' />
		<path d='m21 16-5-5-9 9' />
	</>
));
export const BrushIcon = icon(() => (
	<>
		<path d='M18.5 3.5a2.1 2.1 0 0 1 3 3L12 16l-3-3Z' />
		<path d='M9 13c-2.5 0-4 1.5-4 4 0 1.5-1 2.5-2 3 4 0 8-1 8-5' />
	</>
));
export const BoxIcon = icon(() => (
	<>
		<path d='M3 7.5 12 3l9 4.5v9L12 21l-9-4.5Z' />
		<path d='m3 7.5 9 4.5 9-4.5' />
		<path d='M12 12v9' />
	</>
));
export const LockIcon = icon(() => (
	<>
		<rect x='4.5' y='10.5' width='15' height='10' rx='2.5' />
		<path d='M8 10.5V7.5a4 4 0 0 1 8 0v3' />
	</>
));
export const ClipboardIcon = icon(() => (
	<>
		<rect x='5' y='4.5' width='14' height='16.5' rx='2.5' />
		<path d='M9 3h6v3H9Z' />
	</>
));
export const KeyboardIcon = icon(() => (
	<>
		<rect x='2.5' y='6' width='19' height='12' rx='2.5' />
		<path d='M7 10h.01M11 10h.01M15 10h.01M8 14h8' />
	</>
));
export const HandIcon = icon(() => (
	<>
		<path d='M9 11V5a1.5 1.5 0 0 1 3 0v5' />
		<path d='M12 10V4a1.5 1.5 0 0 1 3 0v6' />
		<path d='M15 10V6a1.5 1.5 0 0 1 3 0v8a7 7 0 0 1-7 7h-.5a6 6 0 0 1-4.6-2.2L3.5 15a1.6 1.6 0 0 1 2.4-2L9 15.5V11' />
	</>
));
export const SpeakerIcon = icon(() => (
	<>
		<path d='M4 9.5h3.5L12 5.5v13l-4.5-4H4Z' />
		<path d='M16 9a4 4 0 0 1 0 6' />
		<path d='M18.5 6.5a7.5 7.5 0 0 1 0 11' />
	</>
));
export const SpeakerOffIcon = icon(() => (
	<>
		<path d='M4 9.5h3.5L12 5.5v13l-4.5-4H4Z' />
		<path d='m16 9.5 5 5M21 9.5l-5 5' />
	</>
));
export const ServerIcon = icon(() => (
	<>
		<rect x='3.5' y='4' width='17' height='7' rx='2.5' />
		<rect x='3.5' y='13' width='17' height='7' rx='2.5' />
		<path d='M7.5 7.5h.01M7.5 16.5h.01' />
	</>
));
export const EyeIcon = icon(() => (
	<>
		<path d='M2.5 12S6 5 12 5s9.5 7 9.5 7-3.5 7-9.5 7-9.5-7-9.5-7Z' />
		<circle cx='12' cy='12' r='3' />
	</>
));
export const FolderIcon = icon(() => (
	<path d='M3.5 7.5A2 2 0 0 1 5.5 5.5h4l2 2.5h7a2 2 0 0 1 2 2v7.5a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2Z' />
));
export const FileIcon = icon(() => (
	<>
		<path d='M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8Z' />
		<path d='M14 3v5h5' />
	</>
));
export const TerminalIcon = icon(() => (
	<>
		<path d='m5 8 4 4-4 4' />
		<path d='M12 17h7' />
	</>
));
export const PencilIcon = icon(() => (
	<>
		<path d='M4 20h4L19 9a2.8 2.8 0 0 0-4-4L4 16Z' />
		<path d='m13.5 6.5 4 4' />
	</>
));
export const WandIcon = icon(() => (
	<>
		<path d='m3 21 10-10' />
		<path d='M15 3v2' />
		<path d='M15 11v2' />
		<path d='M10 8h2' />
		<path d='M18 8h2' />
		<path d='m17.5 5.5 1.5-1.5' />
		<path d='m12.5 5.5-1.5-1.5' />
		<path d='m17.5 10.5 1.5 1.5' />
	</>
));
export const SidebarIcon = icon(() => (
	<>
		<rect x='3' y='4' width='18' height='16' rx='3' />
		<path d='M9.5 4v16' />
	</>
));
export const PopInIcon = icon(() => (
	<>
		<path d='M19 5 12 12' />
		<path d='M12 7v5h5' />
		<path d='M18 15v4a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h4' />
	</>
));
export const SignInIcon = icon(() => (
	<>
		<path d='M14 4h4a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-4' />
		<path d='m10 8 4 4-4 4' />
		<path d='M14 12H4' />
	</>
));
export const SignOutIcon = icon(() => (
	<>
		<path d='M10 4H6a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h4' />
		<path d='m15 8 4 4-4 4' />
		<path d='M19 12H9' />
	</>
));
export const TrashIcon = icon(() => (
	<>
		<path d='M4 7h16' />
		<path d='M9 7V5a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2' />
		<path d='m6 7 1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12' />
		<path d='M10 11v6' />
		<path d='M14 11v6' />
	</>
));
/** Clockwise: start the same thing over. */
export const RestartIcon = icon(() => (
	<>
		<path d='M20 12a8 8 0 1 1-2.3-5.7L20 8.5' />
		<path d='M20 4v4.5h-4.5' />
	</>
));
/** Counter-clockwise: back to how it started. */
export const UndoIcon = icon(() => (
	<>
		<path d='M4 9h10a6 6 0 0 1 0 12h-3' />
		<path d='M8 5 4 9l4 4' />
	</>
));
export const RedoIcon = icon(() => (
	<>
		<path d='M20 9H10a6 6 0 0 0 0 12h3' />
		<path d='m16 5 4 4-4 4' />
	</>
));
export const ResetIcon = icon(() => (
	<>
		<path d='M4 12a8 8 0 1 0 2.3-5.7L4 8.5' />
		<path d='M4 4v4.5h4.5' />
	</>
));
export const RefreshIcon = icon(() => (
	<>
		<path d='M20 11a8 8 0 0 0-14.3-4.5L4 8.5' />
		<path d='M4 4v4.5h4.5' />
		<path d='M4 13a8 8 0 0 0 14.3 4.5l1.7-2' />
		<path d='M20 20v-4.5h-4.5' />
	</>
));
