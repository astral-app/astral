local BELL = { id = "you_bar_notifications_button", path = "^" }
local BUTTON_SIZE = 32
local ICON_SIZE = 18
local SHEET_SETTLE_MS = 500
local t = astral.i18n.t
local settings = astral.settings.values

astral.settings.switch("showFavorites", t("SHOW_FAVORITES"), true, { subtitle = t("SHOW_FAVORITES_SUBTITLE") })
astral.settings.switch("showSettings", t("SHOW_SETTINGS"), true, { subtitle = t("SHOW_SETTINGS_SUBTITLE") })

local SHORTCUTS = {
	favorites = {
		setting = "showFavorites",
		icon = "res://ic_mana_star",
		label = "FAVORITES",
		presses = { { id = "navigation.messages", after = 1, label = t("FAVORITES"), string = "FAVORITES" } },
	},
	settings = {
		setting = "showSettings",
		icon = "res://ic_mana_settings",
		label = "SETTINGS",
		presses = { { id = "you_bar_profile_button" }, { id = "you_tab_settings_button" } },
	},
}

local fn shortcut_button(action)
	local shortcut = SHORTCUTS[action]
	return {
		type = astral.InsertNodeType.View,
		position = astral.InsertPosition.Start,
		width = BUTTON_SIZE,
		height = BUTTON_SIZE,
		fixed = true,
		radius = "surface",
		background = "surface",
		justify = astral.Justify.Center,
		align = astral.Align.Center,
		action = action,
		label = t(shortcut.label),
		children = {
			{
				type = astral.InsertNodeType.Image,
				icon = shortcut.icon,
				width = ICON_SIZE,
				height = ICON_SIZE,
				color = "text",
			},
		},
	}
end

local fn build(action)
	return fn()
		if not settings[SHORTCUTS[action].setting] then
			return nil
		end
		return shortcut_button(action)
	end
end

local fn press_from(presses, index)
	local step = presses[index]
	if not step then
		return
	end
	astral.ui.press(step.id, { after = step.after, label = step.label, string = step.string })
	if presses[index + 1] then
		astral.time.after(SHEET_SETTLE_MS, || -> press_from(presses, index + 1))
	end
end

local fn pressed(_node, action)
	local shortcut = SHORTCUTS[action]
	if shortcut then
		press_from(shortcut.presses, 1)
	end
end

astral.ui.insert(BELL, build("favorites"), pressed)
astral.ui.insert(BELL, build("settings"), pressed)

astral.settings.on_change("showFavorites", astral.ui.refresh)
astral.settings.on_change("showSettings", astral.ui.refresh)
