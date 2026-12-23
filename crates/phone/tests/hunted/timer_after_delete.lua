local pending = { text = "x" }
astral.events.on(astral.Event.Gateway, fn(event)
	if event.type == "MESSAGE_DELETE" then
		pending = nil
	end
end)
astral.time.every(60000, fn()
	astral.state.text = pending.text
end)
