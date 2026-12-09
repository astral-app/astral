<script lang="ts">
	import Avatar from "./Avatar.svelte";
	import Decorated from "./Decorated.svelte";
	import Inserts from "./Inserts.svelte";
	import { decorations, list, nameOf, relabel, type Context, type Report, type World } from "./report.ts";

	let { report, world, ctx }: { report: Report; world: World; ctx: Context } = $props();

	const me = $derived(world.users?.[world.me]);
	const tabs = $derived(list(report.profile_tabs));
	const names = $derived(["Activity", "Wishlist", ...tabs.map((tab) => tab.label)]);
	const selected = $derived(tabs.find((tab) => tab.label === ctx.profileTab));
	const nameKey = $derived(`profile.name:${world.me}`);
</script>

<div class="screen profile">
	<div class="profile-banner" style:background="linear-gradient(135deg, hsl(235 80% 66%), hsl(290 70% 60%))">
		<button class="profile-gear" type="button" onclick={() => ctx.navigate("settings")}>⚙</button>
	</div>
	<Avatar user={me} size={88} extra="profile-avatar"><span class="presence large"></span></Avatar>
	<div class="profile-card">
		<div class="profile-name-line">
			<Decorated specs={decorations(report, nameKey)}><span class="profile-name">{relabel(report, nameKey, nameOf(me))}</span></Decorated>
		</div>
		<div class="profile-username">{me?.username ?? ""}</div>
		<div class="profile-badges"><span class="badge nitro">◆</span><span class="badge astral">✦</span></div>
		<button class="profile-edit" type="button">Edit Profile</button>
	</div>
	<div class="profile-tabs">
		{#each names as name (name)}
			<span class:active={name === ctx.profileTab} onclick={() => ctx.selectProfileTab(name)} role="presentation">{name}</span>
		{/each}
	</div>
	<div class="profile-pane">
		{#if selected}
			<Inserts specs={selected.nodes} press={(action, value) => ctx.push({ kind: "insert", index: selected.index, action, value })} />
		{:else}
			<div class="profile-empty">No recent activity</div>
		{/if}
	</div>
	<button class="profile-open-chat" type="button" onclick={() => ctx.navigate("chat")}>Open #general</button>
</div>
