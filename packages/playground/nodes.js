export function element(tag, className, text) {
	const node = document.createElement(tag);
	if (className) node.className = className;
	if (text !== undefined && text !== null) node.textContent = text;
	return node;
}

export function list(value) {
	return Array.isArray(value) ? value : [];
}

export function css(color, fallback) {
	if (color === undefined || color === null || color === "") return fallback;
	if (color === "text") return "var(--text)";
	if (color === "surface") return "var(--composer)";
	if (typeof color === "number") {
		const argb = color >>> 0;
		const alpha = ((argb >>> 24) & 255) / 255;
		return `rgba(${(argb >>> 16) & 255}, ${(argb >>> 8) & 255}, ${argb & 255}, ${alpha.toFixed(3)})`;
	}
	if (typeof color === "string") return color;
	return fallback;
}

function quad(value) {
	if (typeof value === "number") return `${value}px`;
	if (!Array.isArray(value)) return null;
	const [left = 0, top = 0, right = 0, bottom = 0] = value;
	return `${top}px ${right}px ${bottom}px ${left}px`;
}

export function initials(name) {
	return (name || "?").trim().slice(0, 1).toUpperCase();
}

export function hue(id) {
	let total = 0;
	for (const character of String(id)) total = (total * 31 + character.charCodeAt(0)) % 360;
	return total;
}

export function avatar(user, size = 40) {
	const node = element("div", "avatar", initials(user?.global_name || user?.username));
	node.style.width = node.style.height = `${size}px`;
	node.style.fontSize = `${Math.round(size * 0.42)}px`;
	node.style.background = `hsl(${hue(user?.id ?? "")}, 55%, 52%)`;
	return node;
}

let iconOverrides = new Map();

export function setIconOverrides(overrides) {
	iconOverrides = overrides;
}

function iconSource(value) {
	if (/^(https?|blob):/.test(value)) return value;
	return iconOverrides.get(value.replace(/^res:\/\//, "").replace(/(@\dx)?\.png$/, ""));
}

export function icon(name, size = 18, color) {
	const value = String(name ?? "");
	const source = iconSource(value);
	if (source) {
		const image = element("img", "icon-image");
		image.src = source;
		image.alt = "";
		image.style.width = image.style.height = `${size}px`;
		return image;
	}
	const node = element("span", "icon-glyph");
	node.style.width = node.style.height = `${size}px`;
	node.style.color = css(color, "currentColor");
	node.title = value.replace(/^res:\/\//, "");
	return node;
}

export function pill(spec) {
	const shape = spec.shape ?? "pill";
	const node = element("span", `deco deco-${shape}`);
	if (spec.icon) node.append(icon(spec.icon, 12, spec.tint ?? spec.text_color));
	node.append(document.createTextNode(String(spec.text ?? "")));
	const colors = list(spec.colors).map((color) => css(color));
	const background = colors.length > 1 ? `linear-gradient(90deg, ${colors.join(", ")})` : css(colors[0] ?? spec.color, "var(--blurple)");
	if (shape === "text") node.style.color = css(spec.text_color ?? spec.color, "var(--blurple)");
	else {
		node.style.background = background;
		node.style.color = css(spec.text_color, "#fff");
	}
	if (spec.sheen) node.classList.add("sheen");
	return node;
}

export function decorated(name, specs) {
	const line = element("span", "decorated");
	const leading = list(specs).filter((spec) => !spec.trailing);
	const trailing = list(specs).filter((spec) => spec.trailing);
	line.append(...leading.map(pill), name, ...trailing.map(pill));
	return line;
}

function styleView(node, spec) {
	const style = node.style;
	style.display = "flex";
	style.flexDirection = spec.row ? "row" : "column";
	const axis = { start: "flex-start", center: "center", end: "flex-end", stretch: "stretch" };
	if (spec.justify) style.justifyContent = axis[spec.justify] ?? spec.justify;
	if (spec.align) style.alignItems = axis[spec.align] ?? spec.align;
	const padding = quad(spec.padding);
	if (padding) style.padding = padding;
	const margin = quad(spec.margin);
	if (margin) style.margin = margin;
	if (spec.background !== undefined) style.background = css(spec.background);
	if (spec.radius !== undefined) style.borderRadius = spec.radius === "surface" ? "12px" : `${spec.radius}px`;
	if (spec.width !== undefined) style.width = `${spec.width}px`;
	if (spec.height !== undefined) style.height = `${spec.height}px`;
	if (spec.fill) style.alignSelf = "stretch";
	if (spec.fill && spec.row) style.width = "100%";
	if (spec.fixed) style.flexShrink = "0";
	if (spec.grow) style.flexGrow = "1";
	if (spec.pulse) style.animation = `pulse ${spec.pulse}ms ease-in-out ${spec.pulse_delay ?? 0}ms infinite`;
}

function textNode(spec) {
	const node = element("span", "insert-text");
	const runs = list(spec.runs);
	if (runs.length > 0) {
		for (const run of runs) {
			const part = element("span", null, run.text ?? "");
			if (run.color !== undefined) part.style.color = css(run.color);
			if (run.bold) part.style.fontWeight = "600";
			if (run.italic) part.style.fontStyle = "italic";
			if (run.underline) part.style.textDecoration = "underline";
			node.append(part);
		}
	} else node.textContent = spec.text ?? "";
	if (spec.color !== undefined) node.style.color = css(spec.color);
	if (spec.size) node.style.fontSize = `${spec.size}px`;
	if (spec.bold) node.style.fontWeight = "600";
	if (spec.weight) node.style.fontWeight = String(spec.weight);
	if (spec.font === "monospace") node.style.fontFamily = "var(--mono)";
	if (spec.max_lines) node.style.webkitLineClamp = String(spec.max_lines);
	return node;
}

function imageNode(spec) {
	if (spec.icon && !/^https?:/.test(spec.icon)) return icon(spec.icon, spec.width ?? spec.height ?? 20, spec.color);
	const image = element("img", "insert-image");
	image.src = spec.uri ?? spec.icon ?? "";
	image.alt = spec.label ?? "";
	image.style.objectFit = spec.cover ? "cover" : "contain";
	return image;
}

function leafNode(spec, press) {
	switch (spec.type) {
		case "text":
			return textNode(spec);
		case "image":
			return imageNode(spec);
		case "slider": {
			const slider = element("input", "insert-slider");
			slider.type = "range";
			slider.min = "0";
			slider.max = String(spec.steps ?? 100);
			slider.value = String(Math.round((spec.value ?? 0) * (spec.steps ?? 100)));
			slider.addEventListener("change", () => press(spec.action ?? "slider", Number(slider.value) / (spec.steps ?? 100)));
			return slider;
		}
		case "player":
		case "lottie":
		case "native":
		case "hscroll":
			return element("div", "insert-placeholder", spec.kind ?? spec.type);
		default:
			if (spec.children === undefined && spec.text !== undefined) return textNode(spec);
			if (spec.children === undefined && spec.icon !== undefined) return imageNode(spec);
			return null;
	}
}

export function insertNode(spec, press) {
	if (!spec || typeof spec !== "object") return element("span", null, String(spec ?? ""));
	const leaf = leafNode(spec, press);
	const node = leaf ?? element("div", "insert-view");
	if (!leaf) node.append(...insertNodes(list(spec.children), press));
	if (leaf && spec.type !== "text") styleView(node, { ...spec, row: true });
	if (!leaf) styleView(node, spec);
	if (leaf && spec.margin !== undefined) node.style.margin = quad(spec.margin);
	if (spec.action) {
		node.classList.add("pressable");
		node.addEventListener("click", (event) => {
			event.stopPropagation();
			press(spec.action);
		});
	}
	if (spec.label) node.setAttribute("aria-label", spec.label);
	return node;
}

export function insertNodes(specs, press) {
	const rendered = [];
	const groups = new Map();
	for (const spec of list(specs)) {
		if (!spec?.group) {
			rendered.push(insertNode(spec, press));
			continue;
		}
		if (!groups.has(spec.group)) {
			const group = insertNode({ ...(spec.group_style ?? {}), children: [] }, press);
			const frame = spec.group_frame ? insertNode({ ...spec.group_frame, children: [] }, press) : null;
			if (frame) frame.append(group);
			groups.set(spec.group, group);
			rendered.push(frame ?? group);
		}
		const { group, group_style, group_frame, ...rest } = spec;
		groups.get(spec.group).append(insertNode(rest, press));
	}
	return rendered;
}

export function markdown(text, world) {
	const node = element("div", "content");
	const pattern = /(\*\*[^*]+\*\*|`[^`]+`|<@!?\d+>|\*[^*]+\*|__[^_]+__)/g;
	let last = 0;
	for (const match of String(text ?? "").matchAll(pattern)) {
		node.append(document.createTextNode(text.slice(last, match.index)));
		const token = match[0];
		if (token.startsWith("**")) node.append(element("strong", null, token.slice(2, -2)));
		else if (token.startsWith("__")) node.append(element("u", null, token.slice(2, -2)));
		else if (token.startsWith("`")) node.append(element("code", null, token.slice(1, -1)));
		else if (token.startsWith("<@")) {
			const user = world?.users?.[token.replace(/\D/g, "")];
			node.append(element("span", "mention", `@${user?.global_name ?? user?.username ?? "unknown"}`));
		} else node.append(element("em", null, token.slice(1, -1)));
		last = match.index + token.length;
	}
	node.append(document.createTextNode(String(text ?? "").slice(last)));
	return node;
}
