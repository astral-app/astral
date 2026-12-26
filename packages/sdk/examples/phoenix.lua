for name in astral.phoenix.methods("get") do
	astral.log($"Discord offers {name}")
end

astral.settings.button("clipboard", "Read the clipboard", fn()
	astral.phoenix.call("Clipboard", "getString", nil, fn(text, problem)
		astral.log(problem or $"the clipboard has {#text} letters")
	end)
end)
