astral.ui.style_text(fn(node)
	if node.kind != astral.TextKind.Typing then
		return nil
	end
	return { still = true }
end)
