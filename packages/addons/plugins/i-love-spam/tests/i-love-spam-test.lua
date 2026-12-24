local gateway, receive
astral = {
	log = fn() end,
	Event = { Gateway = "gateway" },
	events = {
		on = fn(_, func)
			gateway = func
		end,
	},
	messages = {
		hook = fn(hooks)
			receive = hooks.receive
		end,
	},
}
dofile(arg[1])

local SPAMMER = 1048576
local message = {
	author = { id = "1", public_flags = SPAMMER + 64 },
	referenced_message = { author = { id = "2", public_flags = SPAMMER } },
}
local replaced = receive(message)
assert(replaced == message, "a spammer's message is replaced")
assert(message.author.public_flags == 64, "only the spammer flag is cleared")
assert(message.referenced_message.author.public_flags == 0, "replies are cleared too")

assert(receive({ author = { id = "3", public_flags = 64 } }) == nil, "clean messages pass untouched")

local ready = { users = { { id = "4", flags = SPAMMER } } }
assert(gateway({ type = astral.DispatchType.Ready, data = ready }) == ready and ready.users[1].flags == 0, "READY users are cleared")

print("i-love-spam ok")
