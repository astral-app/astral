astral.state.busy = false
astral.events.on(astral.Event.Gateway, fn(event)
	if event.type ~= "MESSAGE_CREATE" then return end
	astral.state.busy = true
	if not (event.data.author and event.data.author.bot) then
		astral.time.after(300, fn()
			astral.state.busy = false
		end)
	end
end)
