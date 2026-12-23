astral.ui.patch({ id = "dialog-nobody-captured-" }, fn(node)
	local opened = tonumber(node.key)
	if opened then
		return { opacity = opened.half }
	end
end)
