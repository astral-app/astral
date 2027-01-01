local found = astral.messages.search("hello", { limit = 5 })
if found[1] then
	astral.ui.scroll_to(found[1].message_id, { align = astral.ScrollAlign.Visible })
end

astral.events.on(astral.Event.Gateway, fn(event)
	local channel = event.data.channel_id
	local note = astral.messages.send_local(channel, "Only you can see this.")
	if note then
		astral.messages.edit_local(channel, note, "Only you can still see this.")
		astral.messages.delete_local(channel, note)
	end
	astral.gateway.dispatch_many({
		{
			type = astral.DispatchType.TypingStart,
			data = { channel_id = channel, user_id = astral.discord.me() },
		},
	})
	return nil
end, { astral.DispatchType.MessageReactionAdd })

local fn ask_for_lunch(channel)
	local choice = { type = 3, custom_id = "lunch", options = { { label = "Soup", value = "soup" }, { label = "Bread", value = "bread" } } }
	local note = { type = 2, style = 2, label = "Add a note", custom_id = "note:lunch" }
	astral.messages.send_local(channel, {
		content = "What do you want for lunch?",
		components = { { type = 1, components = { choice } }, { type = 1, components = { note } } },
	})
end

astral.messages.on_control("lunch", |used| -> { edit = { content = "Enjoy your " .. used.values[1], components = {} } })
astral.messages.on_control("note", |used| -> { form = {
	id = "note-text",
	title = "A note",
	components = { { type = 18, label = "Note", component = { type = 4, style = 2, custom_id = "text" } } },
} })
astral.messages.on_control("note-text", |used| -> "Your note: " .. used.fields.text)
astral.events.on(astral.Event.MessageCreate, |event| -> ask_for_lunch(event.channel_id))

astral.events.on(astral.Event.MessageDoublePress, fn(press)
	local sent, problem = astral.messages.act(press.message_id, astral.MessageAct.Reply)
	if problem then
		astral.log($"no reply: {problem}")
	end
	return sent
end)
