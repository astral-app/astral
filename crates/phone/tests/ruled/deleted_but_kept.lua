astral.state.pinned = ""
astral.events.on(astral.Event.Gateway, fn(event)
	if event.type == "MESSAGE_CREATE" then
		astral.state.pinned = event.data.id or ""
		astral.state.gone = ""
	elseif event.type == "MESSAGE_DELETE" then
		astral.state.gone = event.data.id or ""
	end
end)
