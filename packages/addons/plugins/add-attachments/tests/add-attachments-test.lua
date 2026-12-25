local action
local requests = {}
local uploads = {}
local toasts = {}
local picked = { name = "cat.png", data = "\0\1\2" }
local nearest = "7"
local existing = { { id = "a1" } }
astral = {
	log = fn() end,
	i18n = { t = |key| -> key },
	json = { decode = |value| -> value },
	base64 = { encode = |value| -> "b64:" .. #value },
	discord = {
		me = || -> "1",
		fetch = fn(kind, target, done, options)
			requests[#requests + 1] = { kind = kind, target = target, fresh = options.fresh }
			done(nearest == target.message_id and { id = nearest, attachments = existing } or nil, "missing")
		end,
		request = fn(request, done)
			requests[#requests + 1] = request
			if request.method == "POST" then
				done({ ok = true, body = { attachments = { { id = "0", upload_url = "https://uploads.example/x", upload_filename = "tmp/cat.png" } } } })
			else
				done({ ok = true })
			end
		end,
	},
	net = {
		request = fn(options, done)
			uploads[#uploads + 1] = options
			done({ ok = true, status = 200 })
		end,
	},
	files = {
		pick = fn(_, done)
			done(picked)
		end,
	},
	ui = {
		message_action = fn(_, func, options)
			action = { press = func, when = options.when }
		end,
		toast = fn(title)
			toasts[#toasts + 1] = title
		end,
	},
}
dofile(arg[1])

local fn node(message)
	return { channel_id = "5", message_id = "7", message = || -> message }
end

assert(action.when(node({ author = { id = "1" }, type = 0 })), "own messages can take attachments")
assert(not action.when(node({ author = { id = "2" }, type = 0 })), "other people's messages cannot")
assert(not action.when(node({ author = { id = "1" }, type = 0, flags = 8192 })), "voice messages cannot")
assert(not action.when(node({ author = { id = "1" }, type = 7 })), "system messages cannot")

action.press(node({ author = { id = "1" }, type = 0 }))
assert(requests[1].path == "/channels/5/attachments" and requests[1].body.files[1].file_size == 3, "it reserves an upload")
assert(uploads[1].method == "PUT" and uploads[1].body_base64 == "b64:3", "it uploads the bytes")
assert(requests[2].kind == "message" and requests[2].target.message_id == "7" and requests[2].fresh, "it reads the message as Discord has it now")
local patch = requests[3]
assert(patch.method == "PATCH" and patch.path == "/channels/5/messages/7", "it edits the message")
assert(#patch.body.attachments == 2 and patch.body.attachments[1].id == "a1", "existing attachments stay")
assert(patch.body.attachments[2].uploaded_filename == "tmp/cat.png", "the upload is attached")
assert(toasts[#toasts] == "ATTACHMENTS_ADDED", "it confirms")

existing = {}
for index = 1, 10 do
	existing[index] = { id = tostring(index) }
end
requests = {}
action.press(node({ author = { id = "1" }, type = 0 }))
assert(toasts[#toasts] == "LIMIT_REACHED" and #requests == 2, "a message filled meanwhile is left alone")

requests = {}
action.press(node({ author = { id = "1" }, type = 0, attachments = existing }))
assert(toasts[#toasts] == "LIMIT_REACHED" and #requests == 0, "a full message is refused before picking")
nearest = "8"
existing = {}
requests = {}
action.press(node({ author = { id = "1" }, type = 0 }))
assert(toasts[#toasts] == "NOT_ADDED" and #requests == 2, "a message deleted meanwhile is not confused with its neighbour")
print("add-attachments ok")
