astral.settings.button("photo", "Take a photo", fn()
	astral.camera.capture(
		{ facing = "front" },
			|photo, reason| -> astral.log(photo?.format or reason)
	)
end)

astral.settings.button("record", "Record a second", fn()
	local request = astral.microphone.record(
		{ seconds = 5 },
			|recording, reason| -> astral.log(recording?.format or reason)
	)
	astral.time.after(1000, || -> astral.microphone.stop(request))
end)

astral.settings.button("tilt", "Read the tilt once", fn()
	local token
	token = astral.motion.start(fn(sample)
		astral.log($"tilted by {sample.pitch}")
		astral.motion.stop(token)
	end, { rate = 5 })
end)
