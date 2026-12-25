import { expect, mock, test } from 'bun:test';

mock.module('~/studio/engine/tools', () => ({
	parseToml: (text: string) => Bun.TOML.parse(text),
	stringifyToml: (table: object) => JSON.stringify(table),
}));

const { hasThemeContent, themeFromToml, themeTable } = await import('~/studio/theme');

const HANDMADE = `
id = "midnight"
name = "Midnight"
version = "1.2.0"
description = "Late"
homepage = "https://example.com"

[[authors]]
name = "adrian"
id = "1"

[colors]
FF1A1A1E = "FF000000"

[tokens]
BACKGROUND_BASE_LOW = "#1e1b2e"

[tokens.TEXT_MUTED]
dark = "#a0a0c0"

[background]
animation = "https://example.com/stars.json"
opacity = 0.4
speed = 2

[tint.backgrounds]
color = "#101020"
saturation = 0.5
blend = "soft"

[radius]
scale = 1.5
avatars = 0.5

[[elements]]
id = "chat-input"
radius = 18
`;

test('a theme keeps the tables the builder has no controls for', () => {
	expect(themeTable(themeFromToml(HANDMADE)) as object).toEqual(Bun.TOML.parse(HANDMADE));
});

test('an edit changes its own field and nothing else', () => {
	const theme = themeFromToml(HANDMADE);

	theme.opacity = 0.8;
	theme.radius = 1;
	theme.surfaces.backgrounds.color = '';

	const { background, radius, tint, elements } = themeTable(theme);

	expect(background).toEqual({
		animation: 'https://example.com/stars.json',
		opacity: 0.8,
		speed: 2,
	});
	expect(radius).toEqual({ avatars: 0.5 });
	expect(tint).toEqual({ backgrounds: { blend: 'soft' } });
	expect(elements).toEqual([{ id: 'chat-input', radius: 18 }]);
	expect(theme.elements).toHaveLength(1);
	expect(theme.animation).toBe('https://example.com/stars.json');
});

test('a theme of only tokens, elements or an animation has something to show', () => {
	const only = (toml: string) => hasThemeContent(themeFromToml(toml));

	expect(only('[tokens]\nTEXT_MUTED = "#ffffff"')).toBe(true);
	expect(only('[[elements]]\nid = "a"\nradius = 2')).toBe(true);
	expect(only('[background]\nanimation = "https://a.b/c.json"')).toBe(true);
	expect(only('[tint.text]\ncolor = "#ffffff"')).toBe(true);
	expect(only('name = "Plain"\n[[authors]]\nname = "a"\nid = "1"')).toBe(false);
});
