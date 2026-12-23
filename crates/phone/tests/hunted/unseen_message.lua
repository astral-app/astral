local seen = {}
astral.events.on(astral.Event.Gateway, fn(event)
	if event.type == "MESSAGE_CREATE" then
		seen[event.data.id] = { count = 0 }
	elseif event.type == "MESSAGE_REACTION_REMOVE" then
		seen[event.data.message_id].count -= 1
	end
end)
