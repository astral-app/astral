phone.always("compact and wide are never both on", fn()
	return phone.eval("return tostring(astral.settings.get('compact') and astral.settings.get('wide'))") == "false"
end)
