local TICK = 1000
local CHAT_OPENS_WITHIN, TEXT_SHOWS_WITHIN = 5000, 1000
local STAYS_FOR_LOOKS = 4
local t = astral.i18n.t
local settings = astral.settings.values

astral.settings.number("seconds", t("SECONDS"), { min = 2, max = 30, step = 1, default = 5, subtitle = t("SECONDS_SUBTITLE") })

local fn sending_text(seconds)
	return t("SENDING", { seconds = seconds })
end

local fn is_open(channel)
	return astral.ui.composer_channel() == channel
end

local fn holds(content)
	return astral.ui.composer_text():find(content, 1, true) != nil
end

local fn put_back(content)
	local draft = astral.ui.composer_text()
	return pcall(astral.ui.insert_text, draft == "" and content or $"{content}\n{draft}", { replace = true })
end

local fn keep_in_composer(content)
	local looks = 0
	return put_back(content) and astral.ui.wait_for(fn()
		if holds(content) then
			looks += 1
		else
			looks = 0
			put_back(content)
		end
		return looks == STAYS_FOR_LOOKS
	end, { within = TEXT_SHOWS_WITHIN })
end

local fn put_back_in_its_chat(channel, content)
	if is_open(channel) and keep_in_composer(content) then
		return true
	end
	astral.ui.open_channel(channel)
	return astral.ui.wait_for(|| -> is_open(channel), { within = CHAT_OPENS_WITHIN }) and keep_in_composer(content)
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
