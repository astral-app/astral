astral.events.on(astral.Event.Gateway, fn(event)
	if event.type == "MESSAGE_REACTION_ADD" then
		astral.state.url = "https://cdn.discordapp.com/emojis/" .. event.data.emoji.id .. ".webp"
	end
end)
