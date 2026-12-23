local deleted
astral.events.on(astral.Event.Gateway, fn(event)
	if event.type == "MESSAGE_DELETE" then
		deleted = event.data.id
	elseif event.type == "TYPING_START" and deleted then
		local names = {}
		astral.state.name = names[deleted].name
	end
end)
