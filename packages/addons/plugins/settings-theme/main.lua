local t = astral.i18n.t

astral.settings.number("dim", t("DIM"), {
	min = 0,
	max = 90,
	step = 5,
	default = 0,
	subtitle = t("DIM_SUBTITLE"),
})

local fn dimmed(color, percent)
	local keep = 1 - percent / 100
	local fn channel(shift)
		return math.floor(((color >> shift) & 0xFF) * keep + 0.5)
	end
	return 0xFF000000 | channel(16) << 16 | channel(8) << 8 | channel(0)
end

local fn themed()
	local background = astral.ui.app_background()
	if not background then
		return nil
	end
	local percent = astral.settings.values.dim or 0
	local colors = {}
	for index, color in ipairs(background.colors) do
		colors[index] = dimmed(color, percent)
	end
	return { angle = background.angle, colors = colors }
end

astral.ui.patch({ id = "settings-phone", type = astral.PatchNodeType.View }, fn()
	local gradient = themed()
	if not gradient then
		return nil
	end
	return { background = 0, gradient = gradient, see_through = true }
end)

if astral.ui.style_sheets then
	astral.ui.style_sheets(fn()
		local gradient = themed()
		return gradient and { gradient = gradient }
	end)
end

astral.settings.on_change("dim", fn()
	astral.ui.refresh()
end)
