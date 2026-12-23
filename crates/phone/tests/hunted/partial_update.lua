astral.events.on(astral.Event.Gateway, fn(event)
	if event.type == "MESSAGE_UPDATE" then
		astral.state.last = event.data.author.id
	end
end)
