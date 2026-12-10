import { ask, defaultSettings } from './messages';

type Settings = typeof defaultSettings;

function checkbox(id: string): HTMLInputElement | undefined {
	const element = document.getElementById(id);
	return element instanceof HTMLInputElement ? element : undefined;
}

async function change(input: HTMLInputElement) {
	const value = input.type === 'checkbox' ? input.checked : input.value;
	if (typeof value !== 'boolean') {
		await browser.storage.local.set({ [input.id]: value });
		return;
	}
	const updates = await ask<Record<string, boolean>>({
		op: 'popup_change',
		id: input.id,
		value,
		show_banner: checkbox('showBanner')?.checked ?? true,
		instant_open: checkbox('instantOpen')?.checked ?? false
	});
	for (const [id, checked] of Object.entries(updates)) {
		const target = checkbox(id);
		if (target) target.checked = checked;
	}
	await browser.storage.local.set(updates);
}

document.addEventListener('DOMContentLoaded', async () => {
	const settings = { ...defaultSettings, ...(await browser.storage.local.get(defaultSettings)) } as Settings;
	for (const [key, value] of Object.entries(settings)) {
		const element = checkbox(key);
		if (!element) continue;
		if (element.type === 'checkbox') element.checked = Boolean(value);
		else element.value = String(value);
	}
	document.querySelectorAll('input').forEach(input => input.addEventListener('change', () => void change(input)));
});
