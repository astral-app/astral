astral.state.unread = 0
astral.events.on(astral.Event.Gateway, fn(event)
	if event.type == "MESSAGE_CREATE" then
		astral.state.unread += 1
	elseif event.type == "MESSAGE_DELETE" then
		astral.state.unread -= 1
	end
end)
