local emoji = require("lib.emoji")

astral.ui.composer(fn(text, context)
	local runs = {}
	for _, run in ipairs(astral.text.markdown(text)) do
		if run.style != "emoji" then
			runs[#runs + 1] = run
		end
	end
	for _, run in ipairs(emoji.runs(text, context)) do
		runs[#runs + 1] = run
	end
	return runs
end)
