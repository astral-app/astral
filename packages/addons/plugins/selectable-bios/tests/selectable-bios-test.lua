local patches = {}
astral = {
	log = fn() end,
	ui = {
		patch = fn(selector, func)
			patches[selector.id] = func
		end,
	},
}
dofile(arg[1])
assert(patches["profile-scroll"]({ id = "profile-scroll", key = "" }).selectable == true)
print("selectable-bios ok")
