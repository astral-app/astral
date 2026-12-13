// The model the reference pages come from: the LuaLS annotations the SDK is written in, as
// `crates/site/src/luals.rs` reads them in the site's WASM.
import { parseLuaLibrary } from '../site-wasm.ts';

export type LuaType = string;
export type LuaParam = { name: string; type: LuaType; optional: boolean; doc: string };
export type LuaReturn = { type: LuaType; name?: string; doc: string };
export type LuaFunction = {
	/** As written after `function`: `astral.ui.toast`, `Color:opaque`. */
	name: string;
	/** Who owns it: a namespace (`astral.ui`) or a class (`astral.Color`). */
	owner: string;
	method: boolean;
	params: LuaParam[];
	returns: LuaReturn[];
	generics: string[];
	doc: string;
	line: number;
};
export type LuaField = { name: string; type: LuaType; optional: boolean; doc: string };
export type LuaClass = {
	name: string;
	parent?: string;
	doc: string;
	fields: LuaField[];
	overloads: string[];
	methods: LuaFunction[];
	/** The namespace it was declared under, for grouping; empty before `astral = {}`. */
	namespace: string;
	line: number;
};
export type LuaEnum = {
	name: string;
	doc: string;
	members: { key: string; value: string; doc: string }[];
	line: number;
};
export type LuaAlias = {
	name: string;
	type: LuaType;
	doc: string;
	variants: { value: string; doc: string }[];
	line: number;
};
export type LuaNamespace = {
	name: string;
	doc: string;
	functions: LuaFunction[];
	fields: LuaField[];
	line: number;
};
export type LuaLibrary = {
	file: string;
	namespaces: LuaNamespace[];
	classes: LuaClass[];
	enums: LuaEnum[];
	aliases: LuaAlias[];
};

/**
 * Parses one library file.
 * @param source The file's Lua.
 * @param file Its repository-relative path.
 * @returns Its namespaces, classes, enums and aliases.
 */
export function parseLibrary(source: string, file: string): LuaLibrary {
	return parseLuaLibrary(source, file);
}
