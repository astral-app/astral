local M = {}

local CATBOX = "https://catbox.moe/user/api.php"
local LITTERBOX = "https://litterbox.catbox.moe/resources/internals/api.php"

local fn trim(text)
	return (tostring(text or ""):match("^%s*(.-)%s*$"))
end

local fn http_link(text)
	return text:match("^https?://%S+$") != nil
end

function M.parse_lines(text, separator)
	local pairs_by_key = {}
	for line in (tostring(text or "") .. "\n"):gmatch("(.-)\r?\n") do
		local at = line:find(separator, 1, true)
		local key = at and trim(line:sub(1, at - 1)) or ""
		if key != "" then
			pairs_by_key[key] = trim(line:sub(at + #separator))
		end
	end
	return pairs_by_key
end

function M.host_for(settings)
	if settings.host == "litterbox" then
		return {
			url = LITTERBOX,
			file_field = "fileToUpload",
			fields = { reqtype = "fileupload", time = settings.litterbox_expiry or "24h" },
			headers = {},
			response = "text",
		}
	end
	if settings.host != "custom" then
		return {
			url = CATBOX,
			file_field = "fileToUpload",
			fields = { reqtype = "fileupload" },
			headers = {},
			response = "text",
		}
	end
	local url = trim(settings.custom_url)
	if not http_link(url) or not url:match("^https://") then
		return nil
	end
	local json = settings.custom_response == "json"
	local field = trim(settings.custom_file_field)
	return {
		url = url,
		file_field = field != "" and field or "file",
		fields = M.parse_lines(settings.custom_fields, "="),
		headers = M.parse_lines(settings.custom_headers, ":"),
		response = json and "json" or "text",
		json_path = json and trim(settings.custom_json_path) or nil,
	}
end

local fn value_at(value, path)
	for key in tostring(path or ""):gmatch("[^.]+") do
		if type(value) != "table" then
			return nil
		end
		local index = tonumber(key)
		value = value[key] ?? (index and value[index + 1])
	end
	return value
end

function M.read_link(body, host)
	local link = trim(body)
	if host.response == "json" then
		local ok, decoded = pcall(astral.json.decode, body)
		link = ok and value_at(decoded, host.json_path) or nil
	end
	if type(link) != "string" then
		return nil
	end
	link = trim(link)
	return http_link(link) and link or nil
end

return M
