import './playground.css';
import './chrome.css';

import { Match, Show, Switch, createEffect, createMemo, createSignal, onSettled } from 'solid-js';
import { createHotkeys } from '@tanstack/solid-hotkeys';

import {
	BookIcon,
	ClockIcon,
	CodeIcon,
	DownloadIcon,
	ExternalIcon,
	FolderIcon,
	GridIcon,
	LinkIcon,
	ImageIcon,
	PhoneIcon,
	PopInIcon,
	ResetIcon,
	RestartIcon,
	SidebarIcon,
	SlidersIcon,
	TocIcon,
	TerminalIcon,
	WandIcon,
} from '~/ui/icons';
import { Segmented } from '~/ui';

import { QuickOpen, QuickTitle } from './variants/quick/quick-open';
import { CodeEditor, type EditorApi } from './editor/code-editor';
import { EmojiPackBuilder } from './studio/emoji-pack-builder';
import { createVariant, showPicker } from './variants/variant';
import { AssetsDialog } from './discord-assets/assets-dialog';
import { takeReturnedToken } from './publish/github-sign-in';
import { FontPackBuilder } from './studio/font-pack-builder';
import { IconPackBuilder } from './studio/icon-pack-builder';
import { Breadcrumb } from './variants/switcher/breadcrumb';
import { TreeSidebar } from './variants/tree/tree-sidebar';
import { HistoryDialog } from './workspace/history-dialog';
import { PublishDialog } from './publish/publish-dialog';
import { SyncDialog } from './publish/sync-dialog';
import { gpuAvailable, gpuSwitch, setGpuDrawing } from './sim/gpu-mode';
import { ManifestProblems } from './manifest-problems';
import { CommandMenu, type Action } from './commands';
import { ThemeBuilder } from './studio/theme-builder';
import { PhonePopout, createPopout } from './popout';
import { PairDialog } from './publish/pair-dialog';
import { VariantPicker } from './variants/picker';
import { Workspace } from './workspace/workspace';
import { ProjectDialog } from './project-dialog';
import { MODES, Studio, VIEWS } from './studio';
import { Session, fetchText } from './session';
import { Layout, dragHandle } from './layout';
import { Dialogs } from './workspace/dialogs';
import { Debugger } from './debugging/trace';
import { PluginFacts } from './plugin-facts';
import { accountActions } from './account';
import { Outline } from './editor/outline';
import { Console } from './console';
import { Toolbar } from './toolbar';
import { Flow } from './flow/flow';
import { appThemeNamed, Device } from './device';
import { KEYS } from './keys';

/**
 * The playground: an editor for plugins, themes, icon packs and font packs beside a simulated Discord phone.
 * @returns The playground.
 */
export function PlaygroundApp() {
	const session = new Session();
	const debug = new Debugger();
	const studio = new Studio();
	const layout = new Layout();
	const workspace = new Workspace(session);
	const [projectOpen, setProjectOpen] = createSignal(false);
	const [assetsOpen, setAssetsOpen] = createSignal(false);
	const [historyOpen, setHistoryOpen] = createSignal(false);
	const [publishOpen, setPublishOpen] = createSignal(takeReturnedToken());
	const [pairOpen, setPairOpen] = createSignal(false);
	const [syncOpen, setSyncOpen] = createSignal(false);
	const [commandsOpen, setCommandsOpen] = createSignal(false);
	const [filesOpen, setFilesOpen] = createSignal(false);
	const { variant, pick } = createVariant();
	const popout = createPopout(() => session.platform);
	let editor: EditorApi | undefined;
	let top: HTMLElement | undefined;
	let editorColumn: HTMLElement | undefined;

	const isPlugin = () => studio.mode === 'plugin';

	const hasTree = () => variant() === 'tree' && isPlugin() && workspace.sidebar;
	// Variants 2 and 3 switch plugins from the bar's popover or the ⌘P palette instead of a sidebar.
	const hasFinder = () => variant() !== 'tree' && isPlugin();

	function togglePhone() {
		if (popout.window()) {
			popout.popIn();
		} else {
			void popout.popOut();
		}
	}

	onSettled(() => {
		// `?mode=theme` (or `icon-pack`, `font-pack`) opens that builder, as the addons pages' Create buttons do.
		const mode = MODES.find(
			(entry) => entry.mode === new URLSearchParams(location.search).get('mode'),
		)?.mode;

		if (mode) {
			studio.mode = mode;
		}

		const receiver = new URLSearchParams(location.search).get('frames');

		// `?frames=<port>` scrolls and switches channels by itself and reports how long frames took.
		if (receiver && /^\d+$/.test(receiver)) {
			void import('./frame-budget').then(({ measureFrames }) =>
				measureFrames(`http://127.0.0.1:${receiver}/frames`),
			);
		}

		void session.load();
		workspace.start();
		void studio.load(fetchText);
	});

	createEffect(
		() => workspace.collections.changes,
		() => workspace.cloud.schedule(),
	);
	createEffect(
		() => workspace.cloud.profile,
		(profile) => session.control.signIn(profile),
	);
	createEffect(
		() => workspace.cloud.session,
		(token) => session.control.relayFor(token),
	);
	createEffect(
		() => ({ theme: studio.themeSource, emoji: studio.emojiImages }),
		(look) => session.control.wear(look),
	);
	session.control.onTheme((name) => {
		const preset = studio.gradients.find((gradient) => gradient.id === name);

		void (preset ? studio.showGradient(preset) : studio.showAppTheme(appThemeNamed(name)));
	});
	createEffect(
		() => [studio.appTheme, studio.gradient?.id] as const,
		([theme, gradient]) => session.control.recolor(theme, gradient ?? theme),
	);

	// Every edit saves: code and Flow positions alike, a moment after the last change.
	createEffect(
		() => [session.source, session.flowPositions],
		() => workspace.autosave(),
	);

	createEffect(
		() => JSON.stringify(studio.theme),
		() => {
			const timeout = setTimeout(() => studio.persist(), 400);

			return () => clearTimeout(timeout);
		},
	);

	createEffect(
		() =>
			`${JSON.stringify(studio.iconPack.aliases)}|${Object.keys(studio.iconPack.icons).join()}`,
		() => studio.syncIcons(),
	);

	createEffect(
		() => studio.mode,
		(mode) => {
			if (mode === 'icon-pack') {
				session.navigate('icons');
			} else if (session.route === 'icons' || mode !== 'plugin') {
				session.navigate('chat');
			}
		},
	);

	// A run that fails opens the console, so the error is never folded away.
	createEffect(
		() => Boolean(session.control.problem),
		(failed) => {
			if (failed) {
				layout.showPanel();
			}
		},
	);

	function pickView(value: string | null) {
		const view = VIEWS[studio.mode].find((entry) => entry.view === value)?.view;

		if (view) {
			studio.setView(view);
		}
	}

	function format() {
		editor?.replace(session.formatted());
		session.run();
	}

	// ⌘S out of habit: tidy the code and save now rather than after the debounce.
	function save() {
		format();
		workspace.saveNow();
	}

	function exportAddon() {
		if (!isPlugin()) {
			studio.exportAddon();

			return;
		}

		format();
		session.exportPlugin(workspace.title);
	}

	async function share() {
		format();
		await session.share(workspace.title);
	}

	async function pushToDevice() {
		format();
		await session.pushToDevice(workspace.title);
		layout.showPanel();
	}

	async function toggleTapRecording() {
		if (!session.tapRecording) {
			await session.startTapRecording();
			layout.showPanel();

			return;
		}

		const lua = session.stopTapRecording();

		if (lua) {
			editor?.insert(lua);
		}

		layout.showPanel();
	}

	async function captureDeviceScreen() {
		await session.captureDeviceScreen(workspace.title);
		layout.showPanel();
	}

	function toggleSidebar() {
		workspace.toggleSidebar();
	}

	function openProject() {
		setCommandsOpen(false);
		setProjectOpen(true);
	}

	function toggleConsole() {
		layout.togglePanel();
	}

	function toggleVim() {
		layout.vim = !layout.vim;
		layout.save();
	}

	function toggleOutline() {
		layout.outline = !layout.outline;
		layout.save();
	}

	const actions = createMemo<Action[]>(() => {
		const plugin = isPlugin();
		const list: (Action | false)[] = [
			{
				id: 'project',
				label: 'Project…',
				group: 'Project',
				icon: SlidersIcon,
				keys: KEYS.project,
				run: openProject,
			},
			{
				id: 'export',
				label: 'Export',
				group: 'Project',
				icon: DownloadIcon,
				run: exportAddon,
			},
			plugin && {
				id: 'share',
				label: 'Copy share link',
				group: 'Project',
				icon: LinkIcon,
				run: () => void share(),
			},
			plugin &&
				Boolean(workspace.collections.open) && {
					id: 'history',
					label: 'Version history…',
					group: 'Project',
					icon: ClockIcon,
					run: () => setHistoryOpen(true),
				},
			plugin && {
				id: 'publish',
				label: 'Publish to GitHub…',
				group: 'Project',
				icon: ExternalIcon,
				run: () => {
					format();
					setPublishOpen(true);
				},
			},
			plugin &&
				Boolean(workspace.collections.open) && {
					id: 'github-sync',
					label: 'Sync with GitHub…',
					group: 'Project',
					icon: ExternalIcon,
					run: () => {
						format();
						setSyncOpen(true);
					},
				},
			gpuAvailable() && {
				id: 'gpu',
				label: gpuSwitch() ? 'Draw the phone with HTML' : 'Draw the phone with WebGPU',
				group: 'Project',
				icon: PhoneIcon,
				run: () => setGpuDrawing(!gpuSwitch()),
			},
			plugin && {
				id: 'push',
				label: 'Push to device',
				group: 'Project',
				icon: PhoneIcon,
				run: () => void pushToDevice(),
			},
			{
				id: 'capture',
				label: 'Capture phone screen',
				group: 'Project',
				icon: ImageIcon,
				run: () => void captureDeviceScreen(),
			},
			plugin && {
				id: 'record-taps',
				label: session.tapRecording
					? 'Stop recording and insert the taps as Lua'
					: 'Record taps on the phone',
				group: 'Project',
				icon: PhoneIcon,
				run: () => void toggleTapRecording(),
			},
			plugin && {
				id: 'pair',
				label: 'Pair a phone…',
				group: 'Project',
				icon: PhoneIcon,
				run: () => setPairOpen(true),
			},
			plugin && {
				id: 'discord-assets',
				label: 'Insert a Discord asset',
				group: 'Code',
				icon: GridIcon,
				run: () => setAssetsOpen(true),
			},
			plugin && {
				id: 'restart',
				label: 'Restart',
				group: 'Code',
				icon: RestartIcon,
				keys: KEYS.run,
				run: () => session.reset(),
			},
			plugin && {
				id: 'erase',
				label: "Erase the phone's storage",
				group: 'Code',
				icon: ResetIcon,
				danger: true,
				run: () => void session.control.erase().catch(() => undefined),
			},
			plugin && {
				id: 'format',
				label: 'Format',
				group: 'Code',
				icon: WandIcon,
				keys: KEYS.format,
				run: format,
			},
			plugin && {
				id: 'vim',
				label: layout.vim ? 'Turn off Vim keys' : 'Turn on Vim keys',
				group: 'Code',
				icon: CodeIcon,
				run: toggleVim,
			},
			plugin && {
				id: 'outline',
				label: layout.outline ? 'Hide outline' : 'Show outline',
				group: 'View',
				icon: TocIcon,
				run: toggleOutline,
			},
			{
				id: 'console',
				label: layout.panelHidden ? 'Show console' : 'Hide console',
				group: 'View',
				icon: TerminalIcon,
				keys: KEYS.console,
				run: toggleConsole,
			},
			plugin &&
				variant() === 'tree' && {
					id: 'sidebar',
					label: workspace.sidebar ? 'Hide sidebar' : 'Show sidebar',
					group: 'View',
					icon: SidebarIcon,
					keys: KEYS.sidebar,
					run: toggleSidebar,
				},
			hasFinder() && {
				id: 'files',
				label: 'Open plugin…',
				group: 'Project',
				icon: FolderIcon,
				keys: KEYS.quickOpen,
				run: () => setFilesOpen(true),
			},
			{
				id: 'popout',
				label: popout.window() ? 'Pop phone back in' : 'Pop out phone',
				group: 'View',
				icon: popout.window() ? PopInIcon : ExternalIcon,
				keys: KEYS.popout,
				run: togglePhone,
			},
			...accountActions(workspace),
			{
				id: 'docs',
				label: 'SDK reference',
				group: 'Help',
				icon: BookIcon,
				run: () => void open('/docs', '_blank', 'noopener'),
			},
			!plugin && {
				id: 'reset',
				label: 'Reset project',
				group: 'Help',
				icon: ResetIcon,
				danger: true,
				run: () => studio.reset(),
			},
		];

		return list.filter((entry): entry is Action => Boolean(entry));
	});

	createHotkeys(() => [
		{ hotkey: KEYS.run, callback: () => session.reset(), options: { enabled: isPlugin() } },
		{ hotkey: KEYS.save, callback: save, options: { enabled: isPlugin() } },
		{ hotkey: KEYS.format, callback: format, options: { enabled: isPlugin() } },
		{ hotkey: KEYS.console, callback: toggleConsole },
		{
			hotkey: KEYS.sidebar,
			callback: toggleSidebar,
			options: { enabled: isPlugin() && variant() === 'tree' },
		},
		{
			hotkey: KEYS.quickOpen,
			callback: () => setFilesOpen(!filesOpen()),
			options: { enabled: hasFinder() },
		},
		{ hotkey: KEYS.popout, callback: togglePhone },
		{ hotkey: KEYS.project, callback: openProject },
		{ hotkey: KEYS.commands, callback: () => setCommandsOpen(!commandsOpen()) },
	]);

	const editorDrag = dragHandle({
		move: (event) =>
			top &&
			layout.resizeEditor(
				event.clientX,
				top.getBoundingClientRect(),
				editorColumn?.getBoundingClientRect().left,
			),
		end: () => layout.save(),
		active: (active) => (layout.resizing = active),
	});

	const panelDrag = dragHandle({
		move: (event) =>
			editorColumn && layout.resizePanel(event.clientY, editorColumn.getBoundingClientRect()),
		end: () => layout.save(),
		active: (active) => (layout.resizing = active),
	});

	return (
		<div
			class='pg'
			data-mode={studio.mode}
			data-view={studio.currentView}
			data-panel={layout.panelHidden ? 'hidden' : 'shown'}
			data-layout={variant()}
			data-sidebar={hasTree() ? 'shown' : 'hidden'}
			data-phone={popout.window() ? 'popped' : undefined}
			data-resizing={layout.resizing ? '' : undefined}
		>
			<Toolbar
				studio={studio}
				workspace={workspace}
				actions={actions()}
				openProject={openProject}
				exportAddon={exportAddon}
				account={!hasTree()}
				title={
					variant() === 'switcher'
						? () => (
								<Breadcrumb
									workspace={workspace}
									studio={studio}
									openProject={openProject}
									open={filesOpen()}
									onOpenChange={setFilesOpen}
								/>
							)
						: variant() === 'quick'
							? () => (
									<QuickTitle
										workspace={workspace}
										studio={studio}
										openFiles={() => setFilesOpen(true)}
										openProject={openProject}
									/>
								)
							: undefined
				}
			/>
			<div
				class='pg-main'
				ref={(element) => (top = element)}
				style={{
					'--panel-height': `${layout.panelHeight}px`,
					'--editor-column':
						layout.editorWidth && !popout.window()
							? `${layout.editorWidth}px`
							: undefined,
					'--device-column': popout.window()
						? '0px'
						: layout.editorWidth
							? 'minmax(340px, 1fr)'
							: undefined,
				}}
			>
				<Show when={hasTree()}>
					<TreeSidebar workspace={workspace} />
				</Show>
				<div class='pg-column' ref={(element) => (editorColumn = element)}>
					<section class='pg-panel editor' aria-label='Editor'>
						<div class='pane-tabs'>
							<Show
								when={VIEWS[studio.mode].length > 1}
								fallback={<h2 class='pane-title'>{VIEWS[studio.mode][0].label}</h2>}
							>
								<Segmented
									class='pg-seg'
									aria-label='View'
									options={VIEWS[studio.mode].map(({ view, label }) => ({
										value: view,
										label,
									}))}
									value={studio.currentView}
									onValueChange={(view) => pickView(view)}
								/>
							</Show>
							<Show when={studio.mode === 'plugin'}>
								<PluginFacts session={session} />
							</Show>
						</div>
						<Switch>
							<Match when={studio.currentView === 'code'}>
								<div class={['pane', { 'with-outline': layout.outline }]}>
									<CodeEditor
										value={session.source}
										entries={session.entries}
										problems={session.problems}
										controls={(api) => (editor = api)}
										breakpoints={debug.breakpoints}
										pausedLine={
											session.consoleTab === 'debug'
												? debug.current?.line
												: undefined
										}
										onToggleBreakpoint={(line) => debug.toggle(line)}
										onInput={(value) => session.edited(value)}
										vim={layout.vim}
									/>
									<Show when={layout.outline}>
										<Outline
											source={session.source}
											reveal={(line) => editor?.reveal(line)}
										/>
									</Show>
								</div>
							</Match>
							<Match when={studio.currentView === 'flow'}>
								<div class='pane'>
									<Flow session={session} />
								</div>
							</Match>
							<Match when={studio.currentView === 'toml'}>
								<div class='pane'>
									<textarea
										class={['toml-source', { invalid: studio.themeInvalid }]}
										spellcheck={false}
										aria-label='Theme TOML'
										value={studio.themeText}
										onInput={(event) =>
											studio.editThemeText(event.currentTarget.value)
										}
									/>
									<ManifestProblems
										kind='theme'
										folder={studio.themeFolder}
										text={studio.themeText}
									/>
								</div>
							</Match>
							<Match when={studio.mode === 'theme'}>
								<div class='pane builder'>
									<ThemeBuilder theme={studio.theme} palette={studio.palette} />
									<ManifestProblems
										kind='theme'
										folder={studio.themeFolder}
										text={studio.themeSource}
									/>
								</div>
							</Match>
							<Match when={studio.mode === 'icon-pack'}>
								<div class='pane builder'>
									<IconPackBuilder pack={studio.iconPack} />
								</div>
							</Match>
							<Match when={studio.mode === 'font-pack'}>
								<div class='pane builder'>
									<FontPackBuilder pack={studio.fontPack} />
								</div>
							</Match>
							<Match when={studio.mode === 'emoji-pack'}>
								<div class='pane builder'>
									<EmojiPackBuilder pack={studio.emojiPack} />
								</div>
							</Match>
						</Switch>
					</section>
					<div
						class='splitter splitter-horizontal'
						role='separator'
						aria-orientation='horizontal'
						aria-label='Resize console'
						title='Drag to resize'
						ref={panelDrag}
					/>
					<Console
						session={session}
						plugin={workspace.collections.open?.plugin ?? 'draft'}
						title={workspace.title}
						debug={debug}
						hidden={layout.panelHidden}
						toggle={toggleConsole}
						reveal={(line) => editor?.reveal(line)}
					/>
				</div>
				<Show
					when={popout.window()}
					fallback={
						<>
							<div
								class='splitter splitter-vertical'
								role='separator'
								aria-orientation='vertical'
								aria-label='Resize editor'
								title='Drag to resize, double-click to reset'
								onDblClick={() => layout.resetEditor()}
								ref={editorDrag}
							/>
							<Device
								session={session}
								studio={studio}
								popOut={() => void popout.popOut()}
								tryOnPhone={() => void pushToDevice()}
							/>
						</>
					}
				>
					{(opened) => (
						<PhonePopout
							window={opened()}
							session={session}
							studio={studio}
							popIn={() => popout.popIn()}
						/>
					)}
				</Show>
			</div>
			<ProjectDialog
				open={projectOpen()}
				onOpenChange={setProjectOpen}
				studio={studio}
				workspace={workspace}
				pickExample={(name) => workspace.openExample(name)}
				pickTheme={(id) => void studio.startFromTheme(id, fetchText)}
			/>
			<AssetsDialog
				open={assetsOpen()}
				onOpenChange={setAssetsOpen}
				insert={(text) => editor?.insert(text)}
			/>
			<CommandMenu open={commandsOpen()} actions={actions()} onOpenChange={setCommandsOpen} />
			<Show when={variant() === 'quick'}>
				<QuickOpen open={filesOpen()} onOpenChange={setFilesOpen} workspace={workspace} />
			</Show>
			<HistoryDialog
				open={historyOpen()}
				onOpenChange={setHistoryOpen}
				versions={workspace.history.versions(workspace.collections.open?.plugin ?? '')}
				current={session.source}
				restore={(source) => workspace.restoreVersion(source)}
			/>
			<PublishDialog
				open={publishOpen()}
				onOpenChange={setPublishOpen}
				session={session}
				name={workspace.title}
				plugin={workspace.collections.open?.plugin ?? 'draft'}
			/>
			<SyncDialog
				open={syncOpen()}
				onOpenChange={setSyncOpen}
				session={session}
				workspace={workspace}
			/>
			<PairDialog open={pairOpen()} onOpenChange={setPairOpen} />
			<Dialogs dialogs={workspace.dialogs} />
			<Show when={showPicker}>
				<VariantPicker variant={variant()} pick={pick} />
			</Show>
		</div>
	);
}
