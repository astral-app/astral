<script lang="ts">
	import { Dialog } from "bits-ui";
	import Button from "../../ui/Button.svelte";
	import type { Dialogs } from "./dialogs.svelte.ts";

	let { dialogs }: { dialogs: Dialogs } = $props();

	let name = $state("");
	let collection = $state("");

	$effect(() => {
		const active = dialogs.active;
		if (active?.kind !== "name") return;
		name = active.value;
		collection = active.collection ?? active.collections?.[0]?.id ?? "";
	});

	const title = $derived.by(() => {
		const active = dialogs.active;
		if (!active) return "";
		return active.kind === "unsaved" ? "Save changes?" : active.title;
	});

	function submitName(event: SubmitEvent) {
		event.preventDefault();
		const active = dialogs.active;
		if (active?.kind !== "name" || !name.trim()) return;
		active.resolve({ name: name.trim(), collection });
	}

	function focusAndSelect(input: HTMLInputElement) {
		requestAnimationFrame(() => input.select());
	}
</script>

<Dialog.Root open={dialogs.active !== null} onOpenChange={(open) => !open && dialogs.dismiss()}>
	<Dialog.Portal>
		<Dialog.Overlay class="glass-dialog-overlay" />
		<Dialog.Content class="glass-dialog">
			<Dialog.Title class="glass-dialog-title">{title}</Dialog.Title>
			{#if dialogs.active?.kind === "name"}
				{@const active = dialogs.active}
				<form onsubmit={submitName}>
					<label class="glass-field">
						<span>Name</span>
						<input bind:value={name} spellcheck="false" autocomplete="off" {@attach focusAndSelect} />
					</label>
					{#if active.collections && active.collections.length > 1}
						<label class="glass-field">
							<span>Collection</span>
							<select bind:value={collection}>
								{#each active.collections as option (option.id)}<option value={option.id}>{option.name}</option>{/each}
							</select>
						</label>
					{/if}
					<div class="glass-dialog-actions">
						<Button onclick={() => dialogs.dismiss()}>Cancel</Button>
						<Button tone="primary" type="submit" disabled={!name.trim()}>{active.confirm}</Button>
					</div>
				</form>
			{:else if dialogs.active?.kind === "unsaved"}
				{@const active = dialogs.active}
				<Dialog.Description class="glass-dialog-message">
					{active.name} has changes that aren't saved. They are lost if you leave without saving.
				</Dialog.Description>
				<div class="glass-dialog-actions">
					<Button tone="danger" onclick={() => active.resolve("discard")}>Don't save</Button>
					<span class="glass-dialog-spacer"></span>
					<Button onclick={() => active.resolve("cancel")}>Cancel</Button>
					<Button tone="primary" onclick={() => active.resolve("save")}>Save</Button>
				</div>
			{:else if dialogs.active?.kind === "confirm"}
				{@const active = dialogs.active}
				<Dialog.Description class="glass-dialog-message">{active.message}</Dialog.Description>
				<div class="glass-dialog-actions">
					<Button onclick={() => active.resolve(false)}>Cancel</Button>
					<Button tone="danger" onclick={() => active.resolve(true)}>{active.confirm}</Button>
				</div>
			{:else if dialogs.active?.kind === "notice"}
				{@const active = dialogs.active}
				<Dialog.Description class="glass-dialog-message">{active.message}</Dialog.Description>
				<div class="glass-dialog-actions">
					<Button tone="primary" onclick={() => active.resolve(true)}>OK</Button>
				</div>
			{/if}
		</Dialog.Content>
	</Dialog.Portal>
</Dialog.Root>
