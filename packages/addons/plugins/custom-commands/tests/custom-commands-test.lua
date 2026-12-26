local commands = {}
local stored = {}
local button
local sheets = {}
local disk = {}
astral = {
	log = fn() end,
	OptionType = { String = "string", Boolean = "boolean" },
	ButtonStyle = { Primary = "primary", Danger = "danger" },
	SheetItemType = {
		Heading = "heading",
		Text = "text",
		Code = "code",
		Input = "input",
		Row = "row",
		Buttons = "buttons",
	},
	storage = {
		get = |key| -> stored[key],
		set = fn(key, value)
			stored[key] = value
		end,
	},
	commands = {
		register = fn(command)
			commands[command.name] = command
		end,
		unregister = fn(name)
			commands[name] = nil
		end,
	},
	settings = {
		button = fn(_, _, func)
			button = func
		end,
	},
	ui = {
		sheet = fn(spec, func)
			local sheet = { spec = spec, fn = func }
			fn sheet:update(next)
				self.spec = next
			end
			fn sheet:close()
				self.closed = true
			end
			sheets[#sheets + 1] = sheet
			return sheet
		end,
		toast = fn() end,
		confirm = fn(_, done)
			done(true)
		end,
	},
	files = {
		pick = fn(_, done)
			done({ name = "cat.PNG", data = "\137PNG" })
		end,
		write = fn(name, data)
			disk[name] = data
		end,
		read = |name| -> disk[name],
		remove = fn(name)
			disk[name] = nil
		end,
		list = fn()
			local names = {}
			for name in pairs(disk) do
				names[#names + 1] = name
			end
			return names
		end,
	},
	time = { now_ms = || -> 1 },
	base64 = {
		encode = |text| -> $"b64:{text}",
		decode = |text| -> text:sub(5),
	},
	i18n = {
		t = |key, values| -> key .. (values?.name and ($":{values.name}") or ""),
	},
}
dofile(arg[1])
button()
sheets[1].fn("create")
local editor = sheets[2]
editor.fn("name", "/Greet")
editor.fn("response", "Hello {{user}}! I am feeling {{mood = great}}.\\nBye")
editor.fn("save")
assert(editor.closed and commands.greet, "saved")
local options = commands.greet.options
assert(options[1].name == "user" and options[1].required and options[2].name == "mood" and not options[2].required)
assert(options[3].name == "ephemeral" and options[3].type == astral.OptionType.Boolean)
local sent = commands.greet.execute({ user = "Ada" })
assert(sent.send.content == "Hello Ada! I am feeling great.\nBye", sent.send.content)
assert(
	commands.greet.execute({ user = "Ada", mood = "fine", ephemeral = true }) == "Hello Ada! I am feeling fine.\nBye"
)
button()
sheets[3].fn("edit:greet")
local edit = sheets[4]
edit.fn("attach")
edit.fn("attach")
assert(edit.spec.items[#edit.spec.items - 1].action == "remove-media:#2")
edit.fn("remove-media:#2")
edit.fn("attach")
edit.fn("name", "hello")
edit.fn("save")
assert(commands.greet == nil and commands.hello, "renamed")
local with_file = commands.hello.execute({ user = "Ada" })
local first = with_file.send.files[1]
assert(#with_file.send.files == 2 and first.name == "cat.PNG")
assert(first.data == "\137PNG" and first.content_type == "image/png")
assert(commands.hello.execute({ user = "Ada", ephemeral = true }) == "EPHEMERAL_WITH_ATTACHMENTS")
local fn disk_count()
	local count = 0
	for _ in pairs(disk) do
		count += 1
	end
	return count
end
assert(disk_count() == 2, "the removed attachment's file is deleted on save")
button()
sheets[5].fn("create")
sheets[6].fn("name", "bad name!")
sheets[6].fn("response", "x")
sheets[6].fn("save")
assert(not sheets[6].closed and sheets[6].spec.items[#sheets[6].spec.items].text == "INVALID_NAME")
sheets[6].fn("name", "x")
sheets[6].fn("response", "{{ephemeral}}")
sheets[6].fn("save")
assert(sheets[6].spec.items[#sheets[6].spec.items].text == "RESERVED_ARGUMENT")
sheets[6].fn("name", "shrug")
sheets[6].fn("response", "x")
sheets[6].fn("save")
assert(sheets[6].spec.items[#sheets[6].spec.items].text == "NAME_TAKEN_BY_DISCORD", "Discord's own command names are refused")
button()
sheets[7].fn("edit:hello")
sheets[8].fn("delete")
assert(commands.hello == nil and #stored.commands == 0)
assert(disk_count() == 0, "deleting a command deletes its files")

button()
sheets[#sheets].fn("create")
local cyrillic = string.rep("Ж", 90)
sheets[#sheets].fn("name", "privet")
sheets[#sheets].fn("description", cyrillic)
sheets[#sheets].fn("response", "Hi")
sheets[#sheets].fn("save")
assert(commands.privet.description == cyrillic, "a description counts letters, not bytes")
print("custom-commands ok")

button()
sheets[#sheets].fn("create")
local twice = sheets[#sheets]
twice.fn("name", "twice")
twice.fn("response", "{{Name}} and {{name}}")
twice.fn("save")
assert(#commands.twice.options == 2 and commands.twice.options[1].name == "name", "one field, whatever its case")
assert(commands.twice.execute({ name = "Ada" }).send.content == "Ada and Ada")
