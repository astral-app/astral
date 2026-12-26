if astral.ai.available().available then
	astral.ai.generate(
		"Write a haiku about rain.",
		nil,
			|result| -> astral.log(result.text or result.error)
	)
end

fn astral.state.read(picture)
	astral.vision.text(
		picture,
		{ level = "fast" },
			|result| -> astral.log(result.text or result.error)
	)
end

fn astral.state.write_down(recording)
	if astral.speech.available("en-US").available then
		astral.speech.transcribe(
			recording,
			{ format = "m4a" },
				|result| -> astral.log(result.text or result.error)
		)
	end
end
