<script lang="ts">
	import Alert from "./sim/Alert.svelte";
	import ChatScreen from "./sim/ChatScreen.svelte";
	import MessageMenu from "./sim/MessageMenu.svelte";
	import RealScreen from "./sim/RealScreen.svelte";
	import SettingsScreen from "./sim/SettingsScreen.svelte";
	import Sheet from "./sim/Sheet.svelte";
	import Toast from "./sim/Toast.svelte";
	import { list } from "./sim/report.ts";
	import type { Session } from "./session.svelte.ts";
	import type { Studio } from "./studio.svelte.ts";
	import IconPreviewScreen from "./studio/IconPreviewScreen.svelte";

	const FLOW_CUTS: Record<string, number> = { chat: 10, home: 14 };
	const SESSION_CUTS: Record<string, number> = { profile: 36, members: 43 };

	let { session, studio }: { session: Session; studio: Studio } = $props();

	const report = $derived(session.report);
	const world = $derived(report?.world);
	const ctx = $derived(session.context);
	const openSheet = $derived(list(report?.sheets).find((entry) => entry.id === session.sheet));
	const openAlert = $derived(list(report?.alerts).find((entry) => entry.id === session.alert));
	let flowCut = $state<number | null>(null);
	$effect(() => {
		void session.route;
		flowCut = null;
	});
	const flowRoute = $derived(session.route === "home" || session.route === "chat");
	const realScreen = $derived(
		flowRoute ? { name: "flow", cut: flowCut ?? FLOW_CUTS[session.route] } : SESSION_CUTS[session.route] ? { name: "session", cut: SESSION_CUTS[session.route] } : null,
	);
	const realCut = $derived(realScreen?.cut);
	$effect(() => {
		void session.source;
		if (realScreen) session.syncCore();
	});
	const themed = $derived(Object.keys(studio.phoneStyle).length > 0);

	function themeStyle(node: HTMLElement, style: Record<string, string>) {
		let applied: string[] = [];
		const apply = (next: Record<string, string>) => {
			for (const name of applied) node.style.removeProperty(name);
			for (const [name, value] of Object.entries(next)) node.style.setProperty(name, value);
			applied = Object.keys(next);
		};
		apply(style);
		return { update: apply };
	}
</script>

<svelte:head>
	{#if studio.fontRules}
		{@html `<style id="font-pack-preview">${studio.fontRules}</style>`}
	{/if}
</svelte:head>

<div
	class="phone"
	class:themed
	class:font-packed={Boolean(studio.fontRules)}
	style:--pack-font={studio.fontRules ? '"astral-font-pack"' : undefined}
	use:themeStyle={studio.phoneStyle}
>
	{#if realCut}
		<RealScreen name={realScreen?.name ?? "session"} through={realCut} theme={studio.themeSource} emoji={studio.emojiTemplate} navigate={(cut) => (flowCut = cut)} revision={session.coreRevision} />
		{#if session.coreFailure}
			<p class="core-failure">{session.coreFailure}</p>
		{/if}
	{/if}
	<div class="status-bar">
		<span class="status-time">9:41</span>
		<span class="status-icons">
			<svg class="status-signal" viewBox="0 0 18 12" aria-hidden="true"><rect x="0" y="8" width="3" height="4" rx="1" /><rect x="5" y="5.5" width="3" height="6.5" rx="1" /><rect x="10" y="3" width="3" height="9" rx="1" /><rect x="15" y="0" width="3" height="12" rx="1" /></svg>
			<svg class="status-wifi" viewBox="0 0 16 12" aria-hidden="true"><path d="M8 2.3c2.3 0 4.4.9 6 2.4l1.2-1.2A10.2 10.2 0 0 0 8 .6 10.2 10.2 0 0 0 .8 3.5L2 4.7a8.5 8.5 0 0 1 6-2.4Z" /><path d="M8 5.6c1.4 0 2.6.5 3.6 1.4l1.2-1.2A6.8 6.8 0 0 0 8 3.9a6.8 6.8 0 0 0-4.8 1.9L4.4 7A5.1 5.1 0 0 1 8 5.6Z" /><path d="M8 8.9c.5 0 .9.2 1.2.5L8 11.8 6.8 9.4c.3-.3.7-.5 1.2-.5Z" /></svg>
			<span class="status-battery"><span class="status-battery-level"></span></span>
		</span>
	</div>
	<div class="island"></div>
	<div class="display">
		{#if session.route === "icons"}
			<IconPreviewScreen pack={studio.iconPack} />
		{:else if report && world && !realCut}
			{#if session.route.startsWith("settings")}
				<SettingsScreen {report} {ctx} route={session.route} />
			{:else}
				<ChatScreen {report} {world} {ctx} />
			{/if}
		{/if}
	</div>
	<div class="toast-layer" aria-live="polite">
		{#each session.toasts as shown (shown.key)}
			<Toast entry={shown.entry} press={(button) => session.pressToast(shown, button)} close={() => session.closeToast(shown, true)} />
		{/each}
	</div>
	<div class="overlay-layer">
		{#if report && world && session.menu}
			<MessageMenu {report} {world} messageId={session.menu} {ctx} />
		{/if}
		{#if openSheet}
			<Sheet
				entry={openSheet}
				{world}
				act={(action, value) => session.push({ kind: "sheet", sheet: openSheet.id, action, value })}
				dismiss={() => session.push({ kind: "sheet_closed", sheet: openSheet.id })}
			/>
		{/if}
		{#if openAlert}
			<Alert entry={openAlert} answer={(confirmed) => session.push({ kind: "alert", alert: openAlert.id, confirmed })} />
		{/if}
	</div>
	<div class="home-indicator"></div>
</div>
