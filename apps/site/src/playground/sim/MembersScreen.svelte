<script lang="ts">
	import Avatar from "./Avatar.svelte";
	import Decorated from "./Decorated.svelte";
	import NavBar from "./NavBar.svelte";
	import { decorations, nameOf, relabel, type Context, type Report, type World } from "./report.ts";

	let { report, world, ctx }: { report: Report; world: World; ctx: Context } = $props();

	const users = $derived(Object.values(world.users ?? {}));
</script>

<div class="screen members">
	<NavBar title="Members" back={() => ctx.navigate("chat")} />
	<div class="list-scroll">
		<div class="list-heading">Online — {users.length}</div>
		{#each users as user (user.id)}
			<div class="member-row">
				<Avatar {user} size={36}><span class="presence"></span></Avatar>
				<div>
					<div class="member-line">
						<Decorated specs={decorations(report, `member.name:${user.id}`)}><span class="member-name">{relabel(report, `member.name:${user.id}`, nameOf(user))}</span></Decorated>
						{#if user.bot}<span class="app-tag">APP</span>{/if}
					</div>
					<div class="member-status">{user.bot ? "Playing with plugins" : "Online"}</div>
				</div>
			</div>
		{/each}
	</div>
</div>
