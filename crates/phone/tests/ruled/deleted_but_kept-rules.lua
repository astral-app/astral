phone.always("a deleted message is not kept", fn()
	local pinned = phone.eval("return astral.state.pinned")
	return pinned == "" or phone.eval("return astral.state.gone") != pinned
end)
