local PRESS_DELAY_MS = 50
local REPEAT_GUARD_MS = 1000
local CONFIRM_BUTTON = "^alert%-action:.*%-yes$"
local t = astral.i18n.t

local DIALOGS = {
	{ key = "messages", id = "alert-scroll:delete-message-" },
	{ key = "embeds", id = "alert-scroll:suppress-embeds-" },
}

astral.settings.switch("messages", t("MESSAGES"), true, { subtitle = t("MESSAGES_SUBTITLE") })
astral.settings.switch("embeds", t("EMBEDS"), true, { subtitle = t("EMBEDS_SUBTITLE") })

local fn confirm_button(id)
	local node = astral.ui.node(id)
	if not node then
		return nil
	end
	if node.identifier and node.identifier:match(CONFIRM_BUTTON) then
		return node.identifier
	end
	for _, child in ipairs(node.children or {}) do
		local found = confirm_button(child)
		if found then
			return found
		end
	end
	return nil
end

local fn confirm(dialog)
	local last_message, last_press
	return fn(target)
		local now = astral.time.now_ms()
		if astral.settings.get(dialog.key, true) == false then
			return nil
		end
		if target.key == last_message and now - last_press < REPEAT_GUARD_MS then
			return nil
		end
		last_message, last_press = target.key, now
		astral.time.after(PRESS_DELAY_MS, fn()
			local button = confirm_button(target.node)
			if not button or not astral.ui.press(button) then
				astral.log($"Failed to confirm {dialog.key}")
			end
		end)
		return nil
	end
end

for _, dialog in ipairs(DIALOGS) do
	astral.ui.patch({ id = dialog.id }, confirm(dialog))
end
