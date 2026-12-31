local KEYBOARD_OPENS_WITHIN_MS = 400
local t = astral.i18n.t
local values = astral.settings.values

local behavior = astral.settings.section(t("BEHAVIOR"))
behavior:switch("reply", t("REPLY"), true, { subtitle = t("REPLY_SUBTITLE") })
behavior:switch("edit", t("EDIT"), true, { subtitle = t("EDIT_SUBTITLE") })
behavior:switch("keyboard", t("KEYBOARD"), true)

astral.settings.choice("username", t("USERNAME"), {
	astral.settings.option("mention", t("MENTION")),
	astral.settings.option("profile", t("PROFILE")),
}, "mention")

-- Discord offers an edit only for your own messages, so anyone else's gets the reply.
local fn edit_or_reply(message)
	return (values.edit and astral.messages.act(message, astral.MessageAct.Edit))
		or (values.reply and astral.messages.act(message, astral.MessageAct.Reply))
end

astral.events.on(astral.Event.MessageDoublePress, fn(press)
	if not edit_or_reply(press.message_id) then
		return false
	end
	if not values.keyboard then
		astral.time.after(KEYBOARD_OPENS_WITHIN_MS, || -> astral.ui.focus_composer(false))
	end
	return true
end)

astral.ui.on("message.author:", "press", fn(name)
	if values.username != "mention" or not name.channel_id then
		return false
	end
	local message = astral.discord.message(name.channel_id, name.key)
	local author = message?.author
	-- Nobody can mention a webhook, so its name keeps Discord's own tap.
	return author != nil and not message.webhook_id and astral.ui.insert_text($"@{author.username} ")
end)
