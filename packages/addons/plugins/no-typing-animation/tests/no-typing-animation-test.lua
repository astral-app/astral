local rule
astral = {
	TextKind = { Typing = "typing", Mention = "mention" },
	ui = {
		style_text = fn(value)
			rule = value
		end,
	},
}
dofile(arg[1])

assert(rule.kind == "typing" and rule.still == true, "only typing dots stay still")
print("no-typing-animation ok")
