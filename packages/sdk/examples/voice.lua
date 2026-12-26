astral.commands.register({
	name = "call",
	description = "Says who is talking",
	execute = fn()
		local mine = astral.voice.state()
		if not mine then
			return "You are not in a call."
		end
		local speaking = #astral.voice.speaking()
		local codec = astral.voice.media().audio_codec or "unknown"
		return $"{speaking} of {#astral.voice.members()} people talk, with {codec}."
	end,
})
