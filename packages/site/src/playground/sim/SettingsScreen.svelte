<script lang="ts">
	import Icon from "./Icon.svelte";
	import NavBar from "./NavBar.svelte";
	import NavigationRow from "./NavigationRow.svelte";
	import SettingRow from "./SettingRow.svelte";
	import SettingsGroup from "./SettingsGroup.svelte";
	import { list, type Context, type Report } from "./report.ts";

	let { report, ctx, route }: { report: Report; ctx: Context; route: string } = $props();

	const ACCOUNT: [string, string][] = [
		["Account", "ic_mana_user"],
		["Content & Social", "ic_mana_chat_shield"],
		["Data & Privacy", "ic_mana_shield"],
		["Family Center", "ic_mana_friends"],
	];
	const APP: [string, string][] = [
		["Voice", "ic_mana_microphone"],
		["Notifications", "ic_mana_bell"],
		["Appearance", "ic_mana_paintbrush_thin"],
		["Accessibility", "ic_mana_accessibility"],
		["Language", "ic_mana_language"],
	];
	const sections = $derived(list(report.settings).filter((section) => list(section.rows).length > 0));
</script>

{#snippet iconRows(entries: [string, string][])}
	{#each entries as [title, name] (title)}
		{#snippet mark()}<Icon {name} size={20} />{/snippet}
		<NavigationRow {title} {mark} />
	{/each}
{/snippet}

{#snippet pluginMark()}<span class="plugin-mark">P</span>{/snippet}

{#snippet star()}<span class="astral-star">✦</span>{/snippet}

<div class="screen settings">
	{#if route === "settings/astral"}
		<NavBar title="astral" back={() => ctx.navigate("settings")} />
		<div class="list-scroll">
			<SettingsGroup title="Plugins">
				<NavigationRow title="Playground" detail="main.lua" open={() => ctx.navigate("settings/plugin")} mark={pluginMark} />
			</SettingsGroup>
		</div>
	{:else if route === "settings/plugin"}
		<NavBar title="Playground" back={() => ctx.navigate("settings/astral")} />
		<div class="list-scroll">
			{#if sections.length === 0}<div class="settings-empty">This plugin has no settings.</div>{/if}
			{#each sections as section, index (index)}
				<SettingsGroup title={section.title}>
					{#each list(section.rows) as row (row.key)}<SettingRow {row} {ctx} />{/each}
				</SettingsGroup>
			{/each}
		</div>
	{:else}
		<NavBar title="Settings" back={() => ctx.navigate("profile")} />
		<div class="list-scroll">
			<SettingsGroup title="Account Settings">{@render iconRows(ACCOUNT)}</SettingsGroup>
			<SettingsGroup title="astral">
				<NavigationRow title="astral" open={() => ctx.navigate("settings/astral")} mark={star} />
			</SettingsGroup>
			<SettingsGroup title="App Settings">{@render iconRows(APP)}</SettingsGroup>
		</div>
	{/if}
</div>
