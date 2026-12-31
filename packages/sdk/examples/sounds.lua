if not astral.device.silent_mode() then
	astral.audio.speak("Hello", { language = "en-US" })
end

astral.settings.button("ding", "Play ding.mp3 for a second", fn()
	local ding = astral.audio.play("ding.mp3", { volume = 0.5, handle = true })

	if ding then
		astral.time.after(1000, || -> ding:stop())
	end
end)

astral.haptics.pattern({ { time = 0, intensity = 1, sharpness = 0.5 } })
astral.ui.haptic_pattern({ "light", 80, "heavy" })

astral.settings.button("quiet", "End all of this plugin's sounds", || -> astral.audio.stop())

local chord = { { pitch = 60 }, { pitch = 64, time = 150 }, { pitch = 67, time = 300 } }
astral.audio.prepare(chord, { voice = astral.NoteVoice.Bell })
astral.settings.button("chord", "Play a little tune", || -> astral.audio.notes(chord, { voice = astral.NoteVoice.Bell }))
