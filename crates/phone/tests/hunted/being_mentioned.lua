astral.events.on(astral.Event.MessageCreate, fn(event)
	if event.mentioned then
		error("someone wrote to me")
	end
end)
