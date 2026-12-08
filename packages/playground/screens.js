import { avatar, css, decorated, element, icon, insertNodes, list, markdown } from "./nodes.js";

function nameOf(user) {
	return user?.global_name ?? user?.username ?? "";
}

function label(report, key, fallback) {
	return report.relabels?.[key] ?? fallback;
}

function decorations(report, key) {
	return list(report.decorations?.[key]);
}

function inserts(report, placement, message) {
	return list(report.inserts).filter((entry) => entry.placement === placement && (message === undefined || entry.message === message));
}

function insertArea(entries, ctx, className, message) {
	const area = element("div", className);
	for (const entry of entries) {
		const press = (action, value) => ctx.push({ kind: "insert", index: entry.index, selector: entry.selector, message, action, value });
		area.append(...insertNodes(entry.nodes, press));
	}
	return area;
}

function appTag(user) {
	return user?.bot ? element("span", "app-tag", "APP") : null;
}

function header(title, { back, trailing, decorate }) {
	const bar = element("div", "nav-bar");
	const left = element("button", "nav-back", back ? "‹" : "");
	left.type = "button";
	if (back) left.addEventListener("click", back);
	const middle = element("div", "nav-title");
	middle.append(decorate ?? title);
	bar.append(left, middle, trailing ?? element("div", "nav-spacer"));
	return bar;
}

function messageRow(message, report, ctx, grouped) {
	const author = message.author;
	const row = element("div", `message${grouped ? " grouped" : ""}`);
	const style = report.backgrounds?.[message.id];
	if (style) {
		row.style.background = css(style.color);
		if (style.radius !== undefined) row.style.borderRadius = `${style.radius}px`;
		if (style.bubble) row.classList.add("bubble");
	}
	if (list(message.mentions).some((user) => user.id === report.world.me)) row.classList.add("mentioned");
	const gutter = element("div", "gutter");
	if (!grouped) gutter.append(avatar(author, 40));
	const body = element("div", "message-body");
	if (!grouped) {
		const line = element("div", "author-line");
		const name = element("span", "author", label(report, `message.author:${message.id}`, nameOf(author)));
		name.style.color = author.id === report.world.me ? "#c9cdfb" : "";
		const tag = appTag(author);
		line.append(decorated(name, decorations(report, `message.author:${message.id}`)));
		if (tag) line.append(tag);
		line.append(element("span", "timestamp", `Today at 12:0${message.timestamp?.[15] ?? "0"} PM`));
		body.append(line);
	}
	body.append(markdown(message.content, report.world));
	const extra = inserts(report, "message", message.id);
	if (extra.length > 0) body.append(insertArea(extra, ctx, "message-inserts", message.id));
	row.append(gutter, body);
	row.addEventListener("click", () => ctx.openMenu(message.id));
	row.addEventListener("contextmenu", (event) => {
		event.preventDefault();
		ctx.openMenu(message.id);
	});
	return row;
}

function composerButtons(report, ctx) {
	const buttons = list(report.composer_buttons).filter((button) => button.visible !== false);
	return buttons.map((button) => {
		const control = element("button", "composer-icon plugin");
		control.type = "button";
		control.title = button.label;
		control.append(icon(button.icon, 20, button.color ?? "text"));
		control.addEventListener("click", () => ctx.push({ kind: "composer_button", index: button.index }));
		return control;
	});
}

function composer(report, ctx) {
	const wrap = element("div", "composer-wrap");
	const dock = inserts(report, "dock");
	if (dock.length > 0) wrap.append(insertArea(dock, ctx, "composer-dock"));
	const row = element("div", "composer");
	const plus = element("button", "composer-round", "+");
	plus.type = "button";
	const field = element("div", "composer-field");
	const input = element("input", "composer-input");
	const placeholder = label(report, `composer.placeholder:${report.world.channel.id}`, `Message #${report.world.channel.name}`);
	input.placeholder = placeholder;
	input.value = report.composer_text ?? "";
	input.addEventListener("change", () => ctx.push({ kind: "composer_text", text: input.value }));
	const placeholderDecorations = decorations(report, `composer.placeholder:${report.world.channel.id}`);
	if (placeholderDecorations.length > 0 && !input.value) {
		const overlay = element("div", "composer-placeholder");
		overlay.append(decorated(element("span", null, ""), placeholderDecorations));
		field.append(overlay);
	}
	const controls = element("div", "composer-controls");
	controls.append(insertArea(inserts(report, "composer"), ctx, "composer-inserts"), ...composerButtons(report, ctx));
	const emoji = element("button", "composer-icon", "☺");
	emoji.type = "button";
	controls.append(emoji);
	field.prepend(input);
	field.append(controls);
	const send = element("button", `composer-round ${input.value ? "send" : "mic"}`, input.value ? "➤" : "🎙");
	send.type = "button";
	row.append(plus, field, send);
	wrap.append(row);
	return wrap;
}

export function chatScreen(report, ctx) {
	const screen = element("div", "screen chat");
	const channel = report.world.channel;
	const title = element("span", "channel-title");
	const name = element("span", null, label(report, `channel.name:${channel.id}`, channel.name));
	title.append(element("span", "hash", "#"), decorated(name, decorations(report, `channel.name:${channel.id}`)));
	const members = element("button", "nav-action", "👥");
	members.type = "button";
	members.addEventListener("click", () => ctx.navigate("members"));
	screen.append(header(null, { back: () => ctx.navigate("profile"), trailing: members, decorate: title }));
	const top = inserts(report, "header");
	if (top.length > 0) screen.append(insertArea(top, ctx, "header-inserts"));
	const scroller = element("div", "messages");
	const welcome = element("div", "channel-welcome");
	welcome.append(element("div", "welcome-hash", "#"), element("div", "welcome-title", `Welcome to #${channel.name}!`), element("div", "welcome-text", `This is the start of the #${channel.name} channel.`));
	scroller.append(welcome);
	let previous = null;
	for (const message of list(report.world.messages)) {
		scroller.append(messageRow(message, report, ctx, previous?.author?.id === message.author.id));
		previous = message;
	}
	screen.append(scroller, composer(report, ctx));
	return screen;
}

export function membersScreen(report, ctx) {
	const screen = element("div", "screen members");
	screen.append(header("Members", { back: () => ctx.navigate("chat") }));
	const users = Object.values(report.world.users ?? {});
	const scroller = element("div", "list-scroll");
	scroller.append(element("div", "list-heading", `Online — ${users.length}`));
	for (const user of users) {
		const row = element("div", "member-row");
		const name = element("span", "member-name", label(report, `member.name:${user.id}`, nameOf(user)));
		const line = element("div", "member-line");
		line.append(decorated(name, decorations(report, `member.name:${user.id}`)));
		const tag = appTag(user);
		if (tag) line.append(tag);
		const text = element("div");
		text.append(line, element("div", "member-status", user.bot ? "Playing with plugins" : "Online"));
		const picture = avatar(user, 36);
		picture.append(element("span", "presence"));
		row.append(picture, text);
		scroller.append(row);
	}
	screen.append(scroller);
	return screen;
}

export function profileScreen(report, ctx) {
	const screen = element("div", "screen profile");
	const me = report.world.users?.[report.world.me];
	const banner = element("div", "profile-banner");
	banner.style.background = `linear-gradient(135deg, hsl(${235} 80% 66%), hsl(${290} 70% 60%))`;
	const settings = element("button", "profile-gear", "⚙");
	settings.type = "button";
	settings.addEventListener("click", () => ctx.navigate("settings"));
	banner.append(settings);
	const picture = avatar(me, 88);
	picture.classList.add("profile-avatar");
	picture.append(element("span", "presence large"));
	const card = element("div", "profile-card");
	const name = element("span", "profile-name", label(report, `profile.name:${report.world.me}`, nameOf(me)));
	const nameLine = element("div", "profile-name-line");
	nameLine.append(decorated(name, decorations(report, `profile.name:${report.world.me}`)));
	const badges = element("div", "profile-badges");
	badges.append(element("span", "badge nitro", "◆"), element("span", "badge astral", "✦"));
	const edit = element("button", "profile-edit", "Edit Profile");
	edit.type = "button";
	card.append(nameLine, element("div", "profile-username", me?.username ?? ""), badges, edit);
	const tabs = list(report.profile_tabs);
	const strip = element("div", "profile-tabs");
	for (const name of ["Activity", "Wishlist", ...tabs.map((tab) => tab.label)]) strip.append(element("span", name === ctx.profileTab ? "active" : null, name));
	strip.querySelectorAll("span").forEach((tab) => tab.addEventListener("click", () => ctx.selectProfileTab(tab.textContent)));
	const pane = element("div", "profile-pane");
	const selected = tabs.find((tab) => tab.label === ctx.profileTab);
	if (selected) pane.append(...insertNodes(selected.nodes, (action, value) => ctx.push({ kind: "insert", index: selected.index, action, value })));
	else pane.append(element("div", "profile-empty", "No recent activity"));
	const chat = element("button", "profile-open-chat", "Open #general");
	chat.type = "button";
	chat.addEventListener("click", () => ctx.navigate("chat"));
	screen.append(banner, picture, card, strip, pane, chat);
	return screen;
}

function switchControl(on, change) {
	const control = element("button", `switch${on ? " on" : ""}`);
	control.type = "button";
	control.setAttribute("role", "switch");
	control.setAttribute("aria-checked", String(Boolean(on)));
	control.append(element("span", "knob"));
	control.addEventListener("click", (event) => {
		event.stopPropagation();
		change(!on);
	});
	return control;
}

function optionTitle(row) {
	const option = list(row.options).find((candidate) => candidate.value === row.value);
	return option?.title ?? String(row.value ?? "");
}

function rowControl(row, ctx) {
	const set = (value) => ctx.push({ kind: "setting", key: row.key, value });
	switch (row.kind) {
		case "switch":
			return switchControl(row.value === true, set);
		case "choice": {
			const select = element("select", "row-select");
			for (const option of list(row.options)) select.append(new Option(option.title ?? option.value, option.value));
			select.value = row.value ?? "";
			select.addEventListener("change", () => set(select.value));
			return select;
		}
		case "number": {
			const wrap = element("div", "row-number");
			const slider = element("input");
			slider.type = "range";
			slider.min = String(row.min ?? 0);
			slider.max = String(row.max ?? 100);
			slider.step = String(row.step ?? 1);
			slider.value = String(row.value ?? 0);
			const shown = element("span", "row-number-value", String(row.value ?? 0));
			slider.addEventListener("input", () => (shown.textContent = slider.value));
			slider.addEventListener("change", () => set(Number(slider.value)));
			wrap.append(slider, shown);
			return wrap;
		}
		case "text": {
			const input = element("input", "row-text");
			input.value = row.value ?? "";
			input.addEventListener("change", () => set(input.value));
			return input;
		}
		case "color": {
			const input = element("input", "row-color");
			input.type = "color";
			input.value = /^#[0-9a-f]{6}$/i.test(row.value ?? "") ? row.value : "#5865f2";
			input.addEventListener("change", () => set(input.value));
			return input;
		}
		case "button":
			return element("span", "row-chevron", row.detail ? `${row.detail} ›` : "›");
		default:
			return null;
	}
}

function settingRow(row, ctx) {
	const node = element("div", `settings-row kind-${row.kind}`);
	const text = element("div", "settings-row-text");
	text.append(element("div", "settings-row-title", row.title ?? row.key));
	if (row.subtitle) text.append(element("div", "settings-row-subtitle", row.subtitle));
	if (row.kind === "notice") node.prepend(element("span", "notice-mark", "ⓘ"));
	node.append(text);
	const control = rowControl(row, ctx);
	if (control) node.append(control);
	if (row.kind === "button") node.addEventListener("click", () => ctx.push({ kind: "setting_button", key: row.key }));
	if (row.kind === "choice") node.title = optionTitle(row);
	return node;
}

function settingsGroup(title, rows) {
	const group = element("div", "settings-group");
	if (title) group.append(element("div", "settings-group-title", title));
	const card = element("div", "settings-card");
	card.append(...rows);
	group.append(card);
	return group;
}

function navigationRow(title, detail, open, mark) {
	const row = element("div", "settings-row nav");
	if (mark) row.append(mark);
	const text = element("div", "settings-row-text");
	text.append(element("div", "settings-row-title", title));
	row.append(text, element("span", "row-chevron", detail ? `${detail} ›` : "›"));
	row.addEventListener("click", open);
	return row;
}

function iconRows(entries) {
	return entries.map(([title, name]) => navigationRow(title, null, () => {}, icon(name, 20)));
}

function settingsHome(ctx) {
	const screen = element("div", "screen settings");
	screen.append(header("Settings", { back: () => ctx.navigate("profile") }));
	const scroller = element("div", "list-scroll");
	const star = element("span", "astral-star", "✦");
	scroller.append(
		settingsGroup("Account Settings", iconRows([["Account", "ic_mana_user"], ["Content & Social", "ic_mana_chat_shield"], ["Data & Privacy", "ic_mana_shield"], ["Family Center", "ic_mana_friends"]])),
		settingsGroup("astral", [navigationRow("astral", null, () => ctx.navigate("settings/astral"), star)]),
		settingsGroup("App Settings", iconRows([["Voice", "ic_mana_microphone"], ["Notifications", "ic_mana_bell"], ["Appearance", "ic_mana_paintbrush_thin"], ["Accessibility", "ic_mana_accessibility"], ["Language", "ic_mana_language"]])),
	);
	screen.append(scroller);
	return screen;
}

function astralHome(ctx) {
	const screen = element("div", "screen settings");
	screen.append(header("astral", { back: () => ctx.navigate("settings") }));
	const scroller = element("div", "list-scroll");
	scroller.append(settingsGroup("Plugins", [navigationRow("Playground", "main.lua", () => ctx.navigate("settings/plugin"), element("span", "plugin-mark", "P"))]));
	screen.append(scroller);
	return screen;
}

function pluginPage(report, ctx) {
	const screen = element("div", "screen settings");
	screen.append(header("Playground", { back: () => ctx.navigate("settings/astral") }));
	const scroller = element("div", "list-scroll");
	const sections = list(report.settings).filter((section) => list(section.rows).length > 0);
	if (sections.length === 0) scroller.append(element("div", "settings-empty", "This plugin has no settings."));
	for (const section of sections) scroller.append(settingsGroup(section.title, section.rows.map((row) => settingRow(row, ctx))));
	screen.append(scroller);
	return screen;
}

export function settingsScreen(report, ctx, route) {
	if (route === "settings/astral") return astralHome(ctx);
	if (route === "settings/plugin") return pluginPage(report, ctx);
	return settingsHome(ctx);
}

const NATIVE_ACTIONS = [
	["Reply", "ic_mana_chat"],
	["Forward", "ic_mana_chat_arrow_right"],
	["Create Thread", "ic_mana_thread"],
	["Copy Text", "ic_mana_copy"],
	["Mark Unread", "ic_mana_chat_mark_unread"],
	["Pin Message", "ic_mana_pin"],
	["Apps", "ic_mana_apps"],
];

function actionRows(entries, kind, message, ctx) {
	return entries
		.filter((entry) => !entry.hidden?.[message.id])
		.map((entry) => {
			const row = element("div", `menu-row${entry.danger ? " danger" : ""}`);
			row.append(icon(entry.icon, 18), element("span", null, entry.labels?.[message.id] ?? entry.label));
			row.addEventListener("click", () => {
				ctx.closeMenu();
				ctx.push({ kind, index: entry.index, message: message.id });
			});
			return row;
		});
}

export function messageMenu(report, messageId, ctx) {
	const message = list(report.world.messages).find((candidate) => candidate.id === messageId);
	const backdrop = element("div", "backdrop");
	const panel = element("div", "sheet menu");
	panel.append(element("div", "grabber"));
	const reactions = element("div", "menu-reactions");
	for (const emoji of ["👍", "❤️", "😂", "🎉", "👀", "+"]) reactions.append(element("span", "menu-reaction", emoji));
	panel.append(reactions);
	const actions = list(report.actions);
	const top = actions.filter((entry) => entry.place === "top");
	const beforeDelete = actions.filter((entry) => entry.place === "before_delete");
	const rest = actions.filter((entry) => entry.place !== "top" && entry.place !== "before_delete");
	const group = (rows) => {
		if (rows.length === 0) return;
		const card = element("div", "menu-card");
		card.append(...rows);
		panel.append(card);
	};
	group(actionRows(top, "action", message, ctx));
	group(NATIVE_ACTIONS.map(([title, name]) => {
		const row = element("div", "menu-row native");
		row.append(icon(name, 18), element("span", null, title));
		return row;
	}));
	group([...actionRows(rest, "action", message, ctx), ...actionRows(list(report.menu_actions), "menu", message, ctx)]);
	const own = message.author.id === report.world.me;
	const danger = [...actionRows(beforeDelete, "action", message, ctx)];
	if (own) {
		const remove = element("div", "menu-row danger native");
		remove.append(icon("ic_mana_trash", 18), element("span", null, "Delete Message"));
		danger.push(remove);
	}
	group(danger);
	backdrop.addEventListener("click", (event) => {
		if (event.target === backdrop) ctx.closeMenu();
	});
	backdrop.append(panel);
	return backdrop;
}
