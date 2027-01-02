local TICK = 1000
local LOOK_AGAIN = 100
local CHAT_OPENS_WITHIN, TEXT_SHOWS_WITHIN = 5000, 1000
local CHAT_SETTLES = 300
local t = astral.i18n.t
local settings = astral.settings.values

astral.settings.number("seconds", t("SECONDS"), { min = 2, max = 30, step = 1, default = 5, subtitle = t("SECONDS_SUBTITLE") })

local fn sending_text(seconds)
	return t("SENDING", { seconds = seconds })
end

local fn soon(within, check)
	for _ = 1, within // LOOK_AGAIN do
		if check() then
			return true
		end
		astral.sleep(LOOK_AGAIN)
	end
	return check()
end

local fn is_open(channel)
	return astral.ui.composer_channel() == channel
end

local fn holds(content)
	return astral.ui.composer_text():find(content, 1, true) != nil
end

local fn put_back(content)
	local draft = astral.ui.composer_text()
	local text = draft == "" and content or $"{content}\n{draft}"
	return pcall(astral.ui.insert_text, text, { replace = true }) and soon(TEXT_SHOWS_WITHIN, || -> holds(content))
end

local fn put_back_in_its_chat(channel, content)
	if is_open(channel) and put_back(content) then
		return true
	end
	astral.ui.open_channel(channel)
	if not soon(CHAT_OPENS_WITHIN, || -> is_open(channel)) then
		return false
	end
	astral.sleep(CHAT_SETTLES)
	return holds(content) or put_back(content)
end

local fn return_text(channel, content)
	if content != "" and not put_back_in_its_chat(channel, content) then
		astral.ui.copy(content)
		astral.toasts.info(t("COPIED_INSTEAD"))
	end
end

local fn undo(hold)
	hold.done = true
	hold.toast:close()
	astral.async(fn()
		return_text(hold.message.channel_id, hold.message.content)
		hold.message:cancel()
		if hold.has_files then
			astral.toasts.info(t("FILES_AGAIN"))
		end
	end)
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

local fn hold_send(message, context)
	if context.preview or context.operation != "create" then
		return nil
	end
	local hold = {
		message = context,
		left = math.floor(tonumber(settings.seconds) or 5),
		has_files = message.attachments != nil and #message.attachments > 0,
	}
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
