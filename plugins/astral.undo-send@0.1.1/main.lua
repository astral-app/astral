local TICK = 1000
local t = astral.i18n.t
local settings = astral.settings.values

astral.settings.number("seconds", t("SECONDS"), { min = 2, max = 30, step = 1, default = 5, subtitle = t("SECONDS_SUBTITLE") })

local fn sending_text(seconds)
	return t("SENDING", { seconds = seconds })
end

local fn undo(hold)
	hold.done = true
	hold.toast:close()
	hold.message:cancel()
	if hold.message.content != "" then
		astral.ui.insert_text(hold.message.content, { replace = true })
	end
end

local fn tick(hold)
	if hold.done then
		return
	end
	if hold.left <= 0 then
		hold.done = true
		hold.toast:close()
		hold.message:release()
		return
	end
	hold.toast:update({ content = sending_text(hold.left) })
	hold.left -= 1
	astral.time.after(TICK, || -> tick(hold))
end

local fn hold_send(_message, context)
	local hold = { message = context, left = math.floor(tonumber(settings.seconds) or 5) }
	hold.toast = astral.toasts.show({
		content = sending_text(hold.left),
		duration = 0,
		icon = "HourglassIcon",
		buttons = { { content = t("UNDO"), on_press = || -> undo(hold) } },
	})
	tick(hold)
	return astral.net.HOLD
end

astral.messages.hook({ send = hold_send })
