<script lang="ts">
	import Panel from "../ui/Panel.svelte";
	import Segmented from "../ui/Segmented.svelte";
	import { list } from "./sim/report.ts";
	import DevicePreview from "./sim/DevicePreview.svelte";
	import WireScreen from "./sim/WireScreen.svelte";
	import { timeline } from "./sim/timeline.ts";
	import type { ConsoleTab, Session } from "./session.svelte.ts";

	let { session, reveal, toggle, close, hidden }: { session: Session; reveal: (line: number) => void; toggle: () => void; close: () => void; hidden: boolean } = $props();

	const TABS: { tab: ConsoleTab; label: string }[] = [
		{ tab: "log", label: "Log" },
		{ tab: "timeline", label: "Timeline" },
		{ tab: "device", label: "Device" },
		{ tab: "wire", label: "Wire" },
		{ tab: "problems", label: "Problems" },
		{ tab: "events", label: "Events" },
		{ tab: "timers", label: "Timers" },
		{ tab: "calls", label: "Calls" },
		{ tab: "report", label: "Report" },
	];

	const report = $derived(session.report);
	const counts = $derived<Partial<Record<ConsoleTab, number>>>({
		log: list(report?.logs).length,
		problems: session.problems.filter((problem) => problem.severity !== "info").length,
		events: list(report?.events).length,
		timers: list(report?.timers).length,
		calls: list(report?.calls).length,
	});
	const steps = $derived(timeline(report, session.happened));
	const openSheets = $derived(list(report?.sheets).filter((sheet) => !sheet.closed && sheet.spec));
	const openToasts = $derived(session.toasts.map((shown) => shown.entry));
	const hasErrors = $derived(session.problems.some((problem) => problem.severity === "error"));
	const logText = $derived.by(() => {
		const lines = [...list(report?.logs)];
		if (report?.clipboard !== undefined && report?.clipboard !== null) lines.push(`clipboard: ${report.clipboard}`);
		return lines.length > 0 ? lines.join("\n") : "print() and astral.log() output shows here.";
	});
	const reportText = $derived.by(() => {
		if (!report) return "";
		const { world: _world, ...rest } = report;
		return JSON.stringify(rest, null, 2);
	});

	function select(tab: ConsoleTab) {
		session.consoleTab = tab;
		if (hidden) toggle();
	}
</script>

<Panel class="console">
	<nav class="console-tabs" aria-label="Console">
		<Segmented
			label="Console"
			size="small"
			items={TABS.map(({ tab, label }) => ({ value: tab, label, count: counts[tab], alert: tab === "problems" && hasErrors }))}
			value={session.consoleTab}
			select={(tab) => select(tab)}
		/>
		<button class="panel-toggle" type="button" aria-label="Toggle panel" aria-expanded={!hidden} title={hidden ? "Show panel (⌘J)" : "Hide panel (⌘J)"} onclick={toggle}>
			<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 6l4 4 4-4" /></svg>
		</button>
		<button class="panel-toggle panel-close" type="button" aria-label="Close panel" title="Close panel (⌘J brings it back)" onclick={close}>
			<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4.5 4.5l7 7M11.5 4.5l-7 7" /></svg>
		</button>
	</nav>
	{#if report?.error}<div class="error-banner">{report.error}</div>{/if}
	{#if session.deviceNotice}<button class="device-banner" type="button" title="Dismiss" onclick={() => (session.deviceNotice = null)}>{session.deviceNotice}</button>{/if}
	<div class="console-body">
		{#if session.consoleTab === "log"}
			<pre class="console-pre">{logText}</pre>
			{#each session.warnings as warning, index (index)}<pre class="console-pre">{warning}</pre>{/each}
		{:else if session.consoleTab === "wire"}
			<WireScreen />
		{:else if session.consoleTab === "device"}
			<p class="console-muted">Open sheets and toasts drawn from the node tree astral's core sends to Discord.</p>
			{#each openSheets as sheet (sheet.id)}<DevicePreview kind="sheet" spec={sheet.spec} label="sheet {sheet.id}" />{/each}
			{#each openToasts as toast (toast.id)}<DevicePreview kind="toast" spec={toast} label="toast {toast.id}" />{/each}
			{#if openSheets.length === 0 && openToasts.length === 0}<div class="console-empty">No sheet or toast is open.</div>{/if}
		{:else if session.consoleTab === "timeline"}
			{#each steps as step (step.step)}
				<div class="timeline-step">
					<div class="console-row"><code>{step.label}</code><span class="console-muted">{step.step === 0 ? "0 ms" : `+${Math.round(step.at)} ms`}</span></div>
					{#each step.entries as entry, index (index)}
						<div class="timeline-entry"><span class="timeline-kind timeline-{entry.kind}">{entry.kind}</span><code>{entry.text}</code></div>
					{:else}
						<div class="timeline-entry console-muted">no visible effect</div>
					{/each}
				</div>
			{/each}
		{:else if session.consoleTab === "problems"}
			{#each session.problems as problem, index (index)}
				<button class="problem-row problem-{problem.severity}" type="button" onclick={() => reveal(problem.line)}>
					<span class="problem-icon"></span><span class="problem-line">main.lua:{problem.line}</span><span class="problem-message">{problem.message}</span>
				</button>
			{:else}
				<div class="console-empty">No problems. Press ⌘S to format.</div>
			{/each}
		{:else if session.consoleTab === "events"}
			<div class="console-row">
				<code>gateway stream</code>
				<span class="console-muted">six sample dispatches over 4.5 s into astral.Event.Gateway handlers</span>
				<button class="console-fire" type="button" onclick={() => session.playGateway()}>Play</button>
			</div>
			{#each list(report?.gateway) as dispatch, index (index)}
				<div class="timeline-entry"><span class="timeline-kind timeline-gateway">{dispatch.outcome}</span><code>{dispatch.type}</code></div>
			{/each}
			{#each list(report?.events) as entry (entry.index)}
				<div class="console-row">
					<code>{entry.event}</code>
					{#if entry.active}
						<button class="console-fire" type="button" onclick={() => session.push({ kind: "event", index: entry.index })}>Emit</button>
					{:else}
						<span class="console-muted">off</span>
					{/if}
				</div>
			{:else}
				<div class="console-empty">Nothing yet.</div>
			{/each}
		{:else if session.consoleTab === "timers"}
			{#each list(report?.timers) as entry (entry.index)}
				<div class="console-row">
					<code>{entry.repeating ? "every" : "after"} {entry.ms} ms</code>
					<span class="console-muted">{entry.cancelled ? "cancelled" : `fired ${entry.fired}×`}</span>
					{#if entry.cancelled}<span></span>{:else}<button class="console-fire" type="button" onclick={() => session.push({ kind: "timer", index: entry.index })}>Fire now</button>{/if}
				</div>
			{:else}
				<div class="console-empty">Nothing yet.</div>
			{/each}
		{:else if session.consoleTab === "calls"}
			{#each list(report?.calls) as entry, index (index)}
				<div class="console-row"><code>{entry.call}</code><span class="console-muted">{JSON.stringify(entry.args ?? [])}</span></div>
			{:else}
				<div class="console-empty">Nothing yet.</div>
			{/each}
		{:else}
			<pre class="console-pre">{reportText}</pre>
		{/if}
	</div>
</Panel>
