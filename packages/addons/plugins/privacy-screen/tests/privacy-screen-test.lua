local states = {}
astral = {
	ui = {
		privacy_screen = fn(on)
			states[#states + 1] = on
			return true
		end,
	},
}
dofile(arg[1])
assert(states[1] == true, "starting covers the app")
astral.on_stop()
assert(states[2] == false, "stopping uncovers it")
print("privacy-screen ok")
