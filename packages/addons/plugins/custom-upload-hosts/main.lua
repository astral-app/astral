local hosts = require("lib.hosts")
local mime_types = require("lib.mime_types")
local t = astral.i18n.t
local settings = astral.settings.values

local UPLOAD_TIMEOUT_MS = 10 * 60 * 1000

local upload = astral.settings.section(t("UPLOAD"))
upload:choice("host", t("HOST"), {
	astral.settings.option("catbox", t("CATBOX"), t("CATBOX_SUBTITLE")),
	astral.settings.option("litterbox", t("LITTERBOX"), t("LITTERBOX_SUBTITLE")),
	astral.settings.option("custom", t("CUSTOM"), t("CUSTOM_SUBTITLE")),
}, "catbox", { subtitle = t("HOST_SUBTITLE") })
upload:choice("litterbox_expiry", t("EXPIRY"), {
	astral.settings.option("1h", t("EXPIRY_1H")),
	astral.settings.option("12h", t("EXPIRY_12H")),
	astral.settings.option("24h", t("EXPIRY_24H")),
	astral.settings.option("72h", t("EXPIRY_72H")),
}, "24h", { subtitle = t("EXPIRY_SUBTITLE") })

local custom = astral.settings.section(t("CUSTOM"))
custom:text("custom_url", t("CUSTOM_URL"), "", { subtitle = t("CUSTOM_URL_SUBTITLE") })
custom:text("custom_file_field", t("CUSTOM_FILE_FIELD"), "file", { subtitle = t("CUSTOM_FILE_FIELD_SUBTITLE") })
custom:text("custom_fields", t("CUSTOM_FIELDS"), "", { subtitle = t("CUSTOM_FIELDS_SUBTITLE") })
custom:text("custom_headers", t("CUSTOM_HEADERS"), "", { subtitle = t("CUSTOM_HEADERS_SUBTITLE") })
custom:choice("custom_response", t("CUSTOM_RESPONSE"), {
	astral.settings.option("text", t("RESPONSE_TEXT"), t("RESPONSE_TEXT_SUBTITLE")),
	astral.settings.option("json", t("RESPONSE_JSON"), t("RESPONSE_JSON_SUBTITLE")),
}, "text")
custom:text("custom_json_path", t("CUSTOM_JSON_PATH"), "url", { subtitle = t("CUSTOM_JSON_PATH_SUBTITLE") })

local fn send(host, file)
	astral.ui.toast(t("UPLOADING", { name = file.name }))
	astral.net.request({
		method = "POST",
		url = host.url,
		headers = host.headers,
		timeout_ms = UPLOAD_TIMEOUT_MS,
		form = {
			fields = host.fields,
			file = {
				field = host.file_field,
				handle = file.handle,
				name = file.name,
				type = mime_types.of(file.name),
			},
		},
	}, fn(response)
		astral.files.release(file.handle)
		local link = response and response.ok and hosts.read_link(response.body or "", host)
		if not link then
			astral.log($"Failed to upload {file.name} to {host.url}: HTTP {tostring(response and response.status)}", response and response.error)
			return astral.ui.toast(t("UPLOAD_FAILED"))
		end
		astral.ui.insert_text(link .. " ")
		astral.ui.toast(t("UPLOADED"))
	end)
end

astral.ui.composer_button("upload", {
	label = t("UPLOAD_BUTTON"),
	icon = "res://ic_mana_cloud_upload",
}, fn()
	local host = hosts.host_for(settings)
	if not host then
		return astral.ui.toast(t("NO_HOST"))
	end
	astral.files.pick(mime_types.EXTENSIONS, fn(file, reason)
		if not file then
			if reason and reason != "cancelled" then
				astral.log("Failed to pick a file to upload:", reason)
				astral.ui.toast(t("PICK_FAILED"))
			end
			return
		end
		send(host, file)
	end, { handle = true })
end)
