import './studio.css';
import './chrome.css';
import { scrubbedTheme } from './sim/theme-scrub';

import { Match, Show, Switch, createEffect, createMemo, createSignal, onSettled } from 'solid-js';
import { createHotkeys } from '@tanstack/solid-hotkeys';

import {
	BookIcon,
	CodeIcon,
	ExternalIcon,
	FolderIcon,
	GridIcon,
	ImageIcon,
	PhoneIcon,
	PopInIcon,
	ResetIcon,
	RestartIcon,
	SearchIcon,
	SidebarIcon,
	SnowflakeIcon,
	TocIcon,
	TerminalIcon,
	UsersIcon,
	WandIcon,
} from '~/ui/icons';
import { Button, Segmented } from '~/ui';

import { CodeEditor, type EditorApi } from './editor/code-editor';
import { FileTabs } from './editor/file-tabs';
import { droppedMedia, pickedMedia } from './editor/dropped-media';
import { MediaPreview } from './editor/media-preview';
import { recordingClip, startClip, stopClip } from './clip-recorder';
import { BundleBar, BundleBuilder } from './builders/bundle-builder';
import { EmojiPackBuilder } from './builders/emoji-pack-builder';
import { AssetsDialog } from './discord-assets/assets-dialog';
import { FunctionFinder } from './function-finder/function-finder';
import { takeReturnedToken } from './publish/github-sign-in';
import { FontPackBuilder } from './builders/font-pack-builder';
import { PREVIEW_FAMILY, packFaces } from './builders/font-pack';
import { engine, onEngineReplaced } from './engine/engine';
import { ShaderBuilder } from './builders/shader-builder';
import { SoundPackBuilder } from './builders/sound-pack-builder';
import { iconOverrides, pickFiles } from './builders/icon-pack';
import { wearRecipe } from './builders/icon-recipe';
import type { Recipe } from './engine/rust/icon-recipe-recipe.gen';
import { IconPackBuilder } from './builders/icon-pack-builder';
import { HistoryDialog } from './workspace/history-dialog';
import { PublishDialog } from './publish/publish-dialog';
import { SyncDialog } from './publish/sync-dialog';
import { setSnowing, snowing } from './snow/snow-mode';
import { Snow } from './snow/snow';
import { gpuAvailable, gpuSwitch, setGpuDrawing } from './sim/gpu-mode';
import { ManifestProblems } from './manifest-problems';
import { CommandMenu, type Action } from './commands';
import { ThemeBuilder } from './builders/theme-builder';
import { PhonePopout, createPopout } from './popout';
import { MatrixDialog } from './matrix-dialog';
import { PairDialog } from './publish/pair-dialog';
import { CoEditDialog } from './co-edit/co-edit-dialog';
import type UsbDialog from './usb/usb-dialog';
import { PhoneLinkDialog } from './phone-link-dialog';
import { chunkOf, MAIN_FILE } from './workspace/plugin-files';
import { Workspace } from './workspace/workspace';
import { addonActions, projectActions, startActions, type ProjectHost } from './projects/actions';
import { DetailsDialog } from './projects/details-dialog';
import { NewAddonDialog } from './projects/new-addon-dialog';
import { ProjectSidebar } from './projects/sidebar';
import { Studio, VIEWS } from './studio';
import { Session, fetchText } from './session';
import { huntAfterEdits } from './testing/quiet-hunt';
import { Layout, dragHandle } from './layout';
import { Dialogs } from './workspace/dialogs';
import { Debugger } from './debugging/trace';
import { Instruments } from './debugging/instruments';
import { UndoControls } from './undo-controls';
import { PluginFacts } from './plugin-facts';
import { accountActions } from './account';
import { Outline } from './editor/outline';
import { Console } from './console';
import { Toolbar } from './toolbar';
import { TouchTabs, createNarrowWindow, type TouchPane } from './touch-layout';
import { Flow } from './flow/flow';
import { listenForHistoryKeys } from './builders/history-keys';
import { appThemeNamed, Device } from './device';
import { offerToAgent } from './ai/agent-tools';
import { KEYS } from './keys';
import { crowdFromSearch, seedFromSearch, withCrowd, withSeed } from './world-seed';
import { keepStudioOffline } from './offline/keep-offline';
import { offlineAction } from './offline/offline-action';

function hasFiles(event: DragEvent): boolean {
	return event.dataTransfer?.types.includes('Files') ?? false;
}

function dialogOpen(): boolean {
	return document.querySelector('[role=dialog][aria-modal=true]') !== null;
}

/**
 * The studio: an editor for plugins, themes, icon packs and font packs beside a simulated Discord phone.
 * @returns The studio.
 */
export function StudioApp() {
	const session = new Session();
	const debug = new Debugger();
	const instruments = new Instruments();
	const studio = new Studio();
	const layout = new Layout();
	const workspace = new Workspace(session, studio);
	const [detailsOpen, setDetailsOpen] = createSignal(false);
	const [assetsOpen, setAssetsOpen] = createSignal(false);
	const [finderOpen, setFinderOpen] = createSignal(false);
	const [historyOpen, setHistoryOpen] = createSignal(false);
	const [publishOpen, setPublishOpen] = createSignal(takeReturnedToken());
	const [pairOpen, setPairOpen] = createSignal(false);
	const [coEditOpen, setCoEditOpen] = createSignal(false);
	const [usbDialog, setUsbDialog] = createSignal<typeof UsbDialog | undefined>();
	const [usbOpen, setUsbOpen] = createSignal(false);
	const [phoneLink, setPhoneLink] = createSignal<string | undefined>();
	const [matrixOpen, setMatrixOpen] = createSignal(false);
	const [syncOpen, setSyncOpen] = createSignal(false);
	const [commandsOpen, setCommandsOpen] = createSignal(false);
	const [filesOpen, setFilesOpen] = createSignal(false);
	const popout = createPopout(() => session.platform);
	const measuring = new URLSearchParams(location.search).has('frames');
	let editor: EditorApi | undefined;
	let top: HTMLElement | undefined;
	let editorColumn: HTMLElement | undefined;

	huntAfterEdits(session);

	const isPlugin = () => studio.mode === 'plugin';

	const host: ProjectHost = {
		workspace,
		studio,
		showDetails: () => setDetailsOpen(true),
		showHistory: () => setHistoryOpen(true),
		showPublish: () => {
			format();
			setPublishOpen(true);
		},
		showSync: () => {
			format();
			setSyncOpen(true);
		},
	};

	function togglePhone() {
		if (popout.window()) {
			popout.popIn();
		} else {
			void popout.popOut();
		}
	}

	session.control.values.shown = layout.values;
	session.control.stir(seedFromSearch(location.search));
	session.control.gather(crowdFromSearch(location.search));

	onSettled(() => {
		void keepStudioOffline();
	});

	onSettled(() => {
		const receiver = new URLSearchParams(location.search).get('frames');

		// `?frames=<port>` scrolls and switches channels by itself and reports how long frames took.
		if (receiver && /^\d+$/.test(receiver)) {
			void import('./frame-budget').then(({ measureFrames }) =>
				measureFrames(`http://127.0.0.1:${receiver}/frames`),
			);
		}

		void session.load();
		void workspace.start();
		void studio.load(fetchText);
	});

	createEffect(isPlugin, (plugin) => (plugin ? offerToAgent(session) : undefined));
	createEffect(
		() => workspace.projects.changes,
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
		() => ({
			addon: `${studio.mode}:${workspace.projects.open?.addon ?? ''}`,
			edits: isPlugin() ? '' : workspace.signature,
		}),
		({ addon }) => workspace.followOnPhone(addon),
	);
	createEffect(
		() => session.place,
		(place) => {
			if (!place) {
				return;
			}

			if ('line' in place) {
				reveal(place.line, place.path);
				session.place = null;
				return;
			}

			session.consoleTab = 'history';

			if (layout.panelHidden) {
				toggleConsole();
			}
		},
	);
	createEffect(
		() => session.control.chaos,
		(seed) => history.replaceState(history.state, '', withSeed(location.href, seed)),
	);
	createEffect(
		() => session.control.crowd,
		(crowd) => history.replaceState(history.state, '', withCrowd(location.href, crowd)),
	);
	createEffect(
		() => ({
			theme: scrubbedTheme() ?? studio.themeSource,
			shader: studio.shaderLook,
			emoji: studio.emojiImages,
		}),
		(look) => session.control.wear(look),
	);
	createEffect(
		() => {
			const faces = packFaces(studio.fontPack);

			return { family: faces.length > 0 ? PREVIEW_FAMILY : null, faces };
		},
		(font) => {
			const wearFont = () => engine.tool('text_pack_font', { family: font.family });

			wearFont();
			session.control.useFont(font);

			return onEngineReplaced(wearFont);
		},
	);
	session.control.onTheme((name) => {
		const preset = studio.gradients.find((gradient) => gradient.id === name);

		void (preset ? studio.showGradient(preset) : studio.showAppTheme(appThemeNamed(name)));
	});
	createEffect(
		() => [studio.appTheme, studio.gradient?.id] as const,
		([theme, gradient]) => session.control.recolor(theme, gradient ?? theme),
	);

	createEffect(
		() => workspace.signature,
		() => workspace.autosave(),
	);
	createEffect(
		() => session.source,
		() => {
			if (!instruments.running) {
				instruments.clear();
			}
		},
	);

	createEffect(
		() => JSON.stringify([...iconOverrides(studio.iconPack)]),
		() => studio.syncIcons(),
	);
	createEffect(
		() => JSON.stringify(studio.iconPack.recipe ?? null),
		(recipe) => void wearRecipe(JSON.parse(recipe) as Recipe | null),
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

	function reveal(line: number, path = MAIN_FILE) {
		studio.setView('code');

		if (session.openPath === path) {
			editor?.reveal(line);

			return;
		}

		session.openPath = path;
		setTimeout(() => editor?.reveal(line));
	}

	async function dropMedia(event: DragEvent) {
		if (!isPlugin() || !hasFiles(event)) {
			return;
		}

		event.preventDefault();
		await workspace.addMedia(await droppedMedia(event, session.media));
	}

	async function replaceMedia(path: string) {
		const type = path.slice(path.lastIndexOf('.'));
		const [file] = await pickFiles(type, false);

		if (file) {
			await workspace.addMedia([
				{ name: path, bytes: new Uint8Array(await file.arrayBuffer()) },
			]);
		}
	}

	function format() {
		if (isPlugin()) {
			editor?.replace(session.formatted());
			session.run();
		}
	}

	// ⌘S out of habit: tidy the code and save now rather than after the debounce.
	function save() {
		format();
		workspace.saveNow();
	}

	function exportAddon() {
		format();
		void workspace.exportAddon(workspace.projects.open);
	}

	async function openOnPhone() {
		format();
		workspace.saveNow();
		setPhoneLink(await workspace.phoneLink(workspace.projects.open));
	}

	async function pushToDevice() {
		format();
		await session.pushToDevice(workspace.title);
		layout.showPanel();
	}

	async function openUsb() {
		const loaded = await import('./usb/usb-dialog');

		setUsbDialog(() => loaded.default);
		setUsbOpen(true);
	}

	async function toggleHotReload() {
		await session.toggleHotReload(workspace.title);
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

	async function toggleSessionRecording() {
		if (session.sessionRecording) {
			await session.stopSessionRecording();
		} else {
			await session.startSessionRecording();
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

	function openDetails() {
		setCommandsOpen(false);
		setDetailsOpen(true);
	}

	function toggleConsole() {
		layout.togglePanel();
	}

	function toggleVim() {
		layout.vim = !layout.vim;
		layout.save();
	}

	function toggleValues() {
		layout.values = !layout.values;
		layout.save();
		void session.control.showValues(layout.values).catch(() => undefined);
	}

	function toggleOutline() {
		layout.outline = !layout.outline;
		layout.save();
	}

	const actions = createMemo<Action[]>(() => {
		const plugin = isPlugin();
		const list: (Action | false)[] = [
			...addonActions(host, workspace.projects.open),
			Boolean(workspace.projects.open) && {
				id: 'project',
				label: 'Project',
				group: 'Project',
				icon: FolderIcon,
				choices: projectActions(workspace, workspace.projects.open?.project ?? ''),
				run: () => undefined,
			},
			...startActions(workspace).map((action) => ({ ...action, group: 'Project' })),
			gpuAvailable() && {
				id: 'gpu',
				label: gpuSwitch() ? 'Draw the phone with HTML' : 'Draw the phone with WebGPU',
				group: 'Phone',
				icon: PhoneIcon,
				run: () => setGpuDrawing(!gpuSwitch()),
			},
			!plugin && {
				id: 'wear',
				label: workspace.worn.on ? 'Take off my phone' : 'Wear on my phone',
				group: 'Phone',
				icon: PhoneIcon,
				run: () => void workspace.toggleOnPhone(),
			},
			plugin && {
				id: 'push',
				label: 'Push to device',
				group: 'Phone',
				icon: PhoneIcon,
				run: () => void pushToDevice(),
			},
			plugin && {
				id: 'hot-reload',
				label: session.hotReloading ? 'Stop hot reload on device' : 'Hot reload on device',
				group: 'Phone',
				icon: PhoneIcon,
				run: () => void toggleHotReload(),
			},
			{
				id: 'usb-phone',
				label: 'Connect an Android phone over USB…',
				group: 'Phone',
				icon: PhoneIcon,
				unavailable:
					'usb' in navigator
						? undefined
						: 'Only Chrome, Edge and other Chromium browsers can reach a phone over USB',
				run: () => void openUsb(),
			},
			{
				id: 'capture',
				label: 'Capture phone screen',
				group: 'Phone',
				icon: ImageIcon,
				run: () => void captureDeviceScreen(),
			},
			plugin && {
				id: 'record-taps',
				label: session.tapRecording
					? 'Stop recording and insert the taps as Lua'
					: 'Record taps on the phone',
				group: 'Phone',
				icon: PhoneIcon,
				run: () => void toggleTapRecording(),
			},
			{
				id: 'record-session',
				label: session.sessionRecording
					? 'Stop recording the real session'
					: 'Record a real session on the phone',
				group: 'Phone',
				icon: PhoneIcon,
				run: () => void toggleSessionRecording(),
			},
			Boolean(session.realSession) && {
				id: 'replay-session',
				label: 'Replay the real session in the simulator',
				group: 'Phone',
				icon: PhoneIcon,
				run: () => session.replayRealSession(),
			},
			plugin && {
				id: 'matrix',
				label: 'Compare platforms and languages…',
				group: 'Phone',
				icon: GridIcon,
				run: () => setMatrixOpen(true),
			},
			plugin && {
				id: 'pair',
				label: 'Pair a phone…',
				group: 'Phone',
				icon: PhoneIcon,
				run: () => setPairOpen(true),
			},
			plugin && {
				id: 'co-edit',
				label: 'Edit together…',
				group: 'Code',
				icon: UsersIcon,
				run: () => setCoEditOpen(true),
			},
			plugin && {
				id: 'discord-assets',
				label: 'Insert a Discord asset',
				group: 'Code',
				icon: GridIcon,
				run: () => setAssetsOpen(true),
			},
			plugin && {
				id: 'function-by-example',
				label: 'Find a function by example…',
				group: 'Code',
				icon: SearchIcon,
				run: () => setFinderOpen(true),
			},
			{
				id: 'restart',
				label: plugin ? 'Restart' : 'Reload preview',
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
				id: 'new-file',
				label: 'New file…',
				group: 'Code',
				icon: CodeIcon,
				run: () => {
					studio.setView('code');
					void workspace.addFile();
				},
			},
			plugin && {
				id: 'new-media',
				label: 'Add a picture or sound…',
				group: 'Code',
				icon: ImageIcon,
				run: async () => {
					studio.setView('code');
					await workspace.addMedia(await pickedMedia(session.media));
				},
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
				id: 'values',
				label: layout.values ? 'Hide live values' : 'Show live values',
				group: 'Code',
				icon: CodeIcon,
				run: toggleValues,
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
			{
				id: 'sidebar',
				label: workspace.sidebar ? 'Hide projects' : 'Show projects',
				group: 'View',
				icon: SidebarIcon,
				keys: KEYS.sidebar,
				run: toggleSidebar,
			},
			{
				id: 'files',
				label: 'Find an addon…',
				group: 'Project',
				icon: SearchIcon,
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
			{
				id: 'snow',
				label: snowing() ? 'Stop the snow' : 'Let it snow',
				group: 'View',
				icon: SnowflakeIcon,
				run: () => setSnowing(!snowing()),
			},
			recordingClip()
				? {
						id: 'clip-stop',
						label: 'Stop recording and save the clip',
						group: 'View',
						icon: ImageIcon,
						run: () => void stopClip(),
					}
				: false,
			...(['video', 'gif'] as const).map((format) => ({
				id: `clip-${format}`,
				label:
					format === 'gif' ? 'Record a GIF of the phone' : 'Record a video of the phone',
				group: 'View',
				icon: ImageIcon,
				run: () => void startClip(format, workspace.title || 'studio'),
			})),
			{
				id: 'phone-link',
				label: 'Open on a phone…',
				group: 'View',
				icon: ExternalIcon,
				run: () => void openOnPhone(),
			},
			offlineAction(),
			...accountActions(workspace),
			{
				id: 'docs',
				label: 'SDK reference',
				group: 'Help',
				icon: BookIcon,
				run: () => void open('/docs', '_blank', 'noopener'),
			},
		];

		return list.filter((entry): entry is Action => Boolean(entry));
	});

	createHotkeys(() => [
		{ hotkey: KEYS.run, callback: () => session.reset(), options: { enabled: isPlugin() } },
		{ hotkey: KEYS.save, callback: save },
		{ hotkey: KEYS.format, callback: format, options: { enabled: isPlugin() } },
		{ hotkey: KEYS.console, callback: toggleConsole },
		{ hotkey: KEYS.sidebar, callback: toggleSidebar },
		{ hotkey: KEYS.quickOpen, callback: () => setFilesOpen(!filesOpen() && !dialogOpen()) },
		{ hotkey: KEYS.popout, callback: togglePhone },
		{ hotkey: KEYS.project, callback: openDetails },
		{
			hotkey: KEYS.commands,
			callback: () => setCommandsOpen(!commandsOpen() && !dialogOpen()),
		},
	]);

	onSettled(() =>
		listenForHistoryKeys((step) => {
			if (!isPlugin()) {
				workspace.builderSteps[step]();
			}
		}),
	);

	const narrow = createNarrowWindow();
	const [touchPane, setTouchPane] = createSignal<TouchPane>('code');

	createEffect(
		() => !narrow() || touchPane() === 'phone' || Boolean(popout.window()),
		(shown) => session.showPhone(shown),
	);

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
			data-sidebar={workspace.sidebar ? 'shown' : 'hidden'}
			data-phone={popout.window() ? 'popped' : undefined}
			data-resizing={layout.resizing ? '' : undefined}
			data-layout={narrow() ? 'touch' : undefined}
			data-touch-pane={narrow() ? touchPane() : undefined}
		>
			<Toolbar
				quiet={measuring}
				studio={studio}
				workspace={workspace}
				actions={actions()}
				exportAddon={exportAddon}
				finding={filesOpen()}
				onFindingChange={setFilesOpen}
			/>
			<div
				class='pg-main'
				ref={(element) => (top = element)}
				style={{
					'--panel-height': `${layout.panelHeight}px`,
					'--editor-column':
						layout.editorWidth && !popout.window()
							? `minmax(0, ${layout.editorWidth}px)`
							: undefined,
					'--device-column': popout.window()
						? '0px'
						: layout.editorWidth
							? 'minmax(340px, 1fr)'
							: undefined,
				}}
			>
				<Show when={workspace.sidebar}>
					<ProjectSidebar host={host} />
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
							<UndoControls
								of={isPlugin() ? session.steps : workspace.builderSteps}
							/>
							<Show
								when={isPlugin()}
								fallback={
									<Button
										size='sm'
										variant='secondary'
										aria-pressed={workspace.worn.on ? 'true' : 'false'}
										title='Shows this on the paired phone as you edit it. What the phone had on comes back when you stop.'
										onClick={() => void workspace.toggleOnPhone()}
									>
										<PhoneIcon />
										{workspace.worn.on
											? 'Take off my phone'
											: 'Wear on my phone'}
									</Button>
								}
							>
								<PluginFacts session={session} />
							</Show>
						</div>
						<Show when={studio.currentView === 'code' && session.paths.length > 0}>
							<FileTabs session={session} workspace={workspace} />
						</Show>
						<BundleBar workspace={workspace} />
						<Switch>
							<Match when={studio.currentView === 'code'}>
								<div
									class={['pane', { 'with-outline': layout.outline }]}
									onDragOver={(event) =>
										hasFiles(event) && event.preventDefault()
									}
									onDrop={(event) => void dropMedia(event)}
								>
									<Show when={session.openPath} keyed>
										{(path) => (
											<Show
												when={session.media.find(
													({ name }) => name === path,
												)}
												fallback={
													<CodeEditor
														value={session.text}
														lua={path.endsWith('.lua')}
														entries={session.entries}
														path={path}
														files={session.folder}
														media={session.media.map(
															({ name }) => name,
														)}
														onChangeFiles={(files, label) =>
															session.changeFiles(files, label)
														}
														problems={session.problems}
														controls={(api) => (editor = api)}
														breakpoints={
															path === MAIN_FILE
																? debug.breakpoints
																: []
														}
														pausedLine={
															path === MAIN_FILE &&
															session.consoleTab === 'debug'
																? debug.current?.line
																: undefined
														}
														onToggleBreakpoint={
															path === MAIN_FILE
																? (line) => debug.toggle(line)
																: undefined
														}
														heat={instruments.coverageOf(
															chunkOf(session.control.addonId, path),
														)}
														values={
															session.pins.linesOf(path) ??
															session.control.values.linesOf(
																chunkOf(
																	session.control.addonId,
																	path,
																),
															)
														}
														unran={session.control.values.unranOf(
															chunkOf(session.control.addonId, path),
														)}
														onEarlierValues={(line) =>
															session.control.values.earlier(
																chunkOf(
																	session.control.addonId,
																	path,
																),
																line,
															)
														}
														onInput={(value) =>
															session.editedText(value)
														}
														onUndo={() => session.undo()}
														onRedo={() => session.redo()}
														onPost={(text) =>
															void session.control.post(text)
														}
														vim={layout.vim}
													/>
												}
											>
												{(file) => (
													<MediaPreview
														file={file()}
														onReplace={() => void replaceMedia(path)}
													/>
												)}
											</Show>
										)}
									</Show>
									<Show when={layout.outline}>
										<Outline
											source={session.text}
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
							<Match when={studio.mode === 'sound-pack'}>
								<div class='pane builder'>
									<SoundPackBuilder pack={studio.soundPack} />
								</div>
							</Match>
							<Match when={studio.mode === 'shader'}>
								<div class='pane builder'>
									<ShaderBuilder
										shader={studio.shader}
										steps={workspace.builderSteps}
									/>
								</div>
							</Match>
							<Match when={studio.mode === 'bundle'}>
								<div class='pane builder'>
									<BundleBuilder studio={studio} workspace={workspace} />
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
						studio={studio}
						publish={() => setPublishOpen(true)}
						workspace={workspace}
						plugin={workspace.projects.open?.addon ?? 'draft'}
						title={workspace.title}
						debug={debug}
						instruments={instruments}
						hidden={layout.panelHidden}
						toggle={toggleConsole}
						reveal={reveal}
						write={(text) => editor?.replace(text)}
						showFlow={() => studio.setView('flow')}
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
								versions={workspace.history.versions(
									workspace.projects.open?.addon ?? '',
								)}
								restoreVersion={(source) =>
									void workspace.restoreVersion({ source })
								}
								reveal={reveal}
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
			<Show when={narrow()}>
				<TouchTabs pane={touchPane()} onPane={setTouchPane} />
			</Show>
			<DetailsDialog
				open={detailsOpen()}
				onOpenChange={setDetailsOpen}
				session={session}
				studio={studio}
				workspace={workspace}
			/>
			<NewAddonDialog workspace={workspace} />
			<AssetsDialog
				open={assetsOpen()}
				onOpenChange={setAssetsOpen}
				insert={(text) => editor?.insert(text)}
			/>
			<FunctionFinder
				open={finderOpen()}
				onOpenChange={setFinderOpen}
				insert={(call) => editor?.insert(call)}
			/>
			<CommandMenu open={commandsOpen()} actions={actions()} onOpenChange={setCommandsOpen} />
			<HistoryDialog
				open={historyOpen()}
				onOpenChange={setHistoryOpen}
				versions={workspace.history.versions(workspace.projects.open?.addon ?? '')}
				current={workspace.source}
				restore={(version) => void workspace.restoreVersion(version)}
			/>
			<PublishDialog
				open={publishOpen()}
				onOpenChange={setPublishOpen}
				check={() => {
					setPublishOpen(false);
					session.consoleTab = 'ready';

					if (layout.panelHidden) {
						toggleConsole();
					}
				}}
				studio={studio}
				workspace={workspace}
			/>
			<SyncDialog open={syncOpen()} onOpenChange={setSyncOpen} workspace={workspace} />
			<PairDialog open={pairOpen()} onOpenChange={setPairOpen} session={session} />
			<Show when={usbDialog()} keyed>
				{(Shown) => (
					<Shown
						open={usbOpen()}
						onOpenChange={setUsbOpen}
						session={session}
						push={isPlugin() ? pushToDevice : undefined}
					/>
				)}
			</Show>
			<CoEditDialog
				open={coEditOpen()}
				onOpenChange={setCoEditOpen}
				session={session}
				workspace={workspace}
			/>
			<PhoneLinkDialog
				link={phoneLink()}
				onOpenChange={(open) => !open && setPhoneLink(undefined)}
			/>
			<MatrixDialog
				open={matrixOpen()}
				onOpenChange={setMatrixOpen}
				session={session}
				studio={studio}
			/>
			<Dialogs dialogs={workspace.dialogs} />
			<Show when={snowing() && !measuring}>
				<Snow />
			</Show>
		</div>
	);
}
