astral.events.on(astral.Event.Gateway, fn(event)
	if event.type == "MESSAGE_CREATE" then
		astral.state.guild = event.data.guild_id:sub(1, 4)
	end
end)
