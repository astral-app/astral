let overrides = $state(new Map<string, string>());

export function setIconOverrides(next: Map<string, string>) {
	overrides = next;
}

export function iconSource(value: string): string | undefined {
	if (/^(https?|blob):/.test(value)) return value;
	return overrides.get(value.replace(/^res:\/\//, "").replace(/(@\dx)?\.png$/, ""));
}
