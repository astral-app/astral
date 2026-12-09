local t = astral.i18n.t
local settings = astral.settings

local TYPING_PATH = "^/api/v%d+/channels/%d+/typing$"
local HIDDEN_ICON = "res://ic_mana_eye_slash"
local SHOWN_ICON = "res://ic_mana_eye"
local HIDDEN_COLOR = 0xFF949CF7

local hidden = true
local toast

local fn shows_button()
	return settings.get("showButton", true) == true
end

local fn hides_typing()
	return hidden or not shows_button()
end

local button = {
	label = t("SILENT_TYPING"),
	icon = HIDDEN_ICON,
	color = HIDDEN_COLOR,
	visible = shows_button,
}

local fn sync_button()
	button.label = hidden and t("DISABLE_SILENT_TYPING") or t("ENABLE_SILENT_TYPING")
	button.icon = hidden and HIDDEN_ICON or SHOWN_ICON
	button.color = hidden and HIDDEN_COLOR or nil
end

local fn announce()
	if toast then
		toast:close()
	end
	toast = astral.toasts.show({
		title = t("SILENT_TYPING"),
		content = hidden and t("TOGGLED_ON") or t("TOGGLED_OFF"),
	})
end

astral.net.intercept({
	method = "POST",
	path = TYPING_PATH,
	request = || -> hides_typing() and { status = 204 } or nil,
})

astral.ui.composer_button("toggle", button, fn()
	hidden = not hidden
	sync_button()
	astral.ui.haptic("light")
	announce()
	astral.ui.refresh()
end)
sync_button()

settings.on_change("showButton", fn()
	astral.ui.refresh()
end)
