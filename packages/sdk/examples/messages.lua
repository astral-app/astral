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
