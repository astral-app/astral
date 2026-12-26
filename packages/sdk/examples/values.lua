local names = { "ada", "grace", "linus" }
local long = astral.list.filter(names, |name| -> #name > 3)
local loud = astral.list.map(long, |name| -> name:upper())
assert(astral.list.contains(loud, "GRACE") and not astral.list.contains(loud, "ADA"))

local SILENT, SPOILER = 1 << 12, 1 << 3
local bits = astral.flags.combine(SILENT, SPOILER)
assert(astral.flags.all(bits, SILENT, SPOILER))
assert(astral.flags.without(bits, SILENT) == SPOILER)

local granted = astral.flags.combine(
	astral.Permission.MANAGE_MESSAGES,
	astral.Permission.MANAGE_ROLES
)
assert(astral.permissions.all(granted, astral.Permission.MANAGE_MESSAGES))

local older, newer = "300000000000000001", "300000000000000002"
assert(astral.snowflake.is_valid(older) and astral.snowflake.compare(older, newer) == -1)

local config = astral.toml.decode('name = "astral"')
assert(config and astral.toml.encode(config):find("astral"))
