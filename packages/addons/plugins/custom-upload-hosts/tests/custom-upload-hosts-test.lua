package.path = arg[1]:gsub("main%.lua$", "?.lua") .. ";" .. package.path
astral = { json = require("pluto:json") }
local hosts = require("lib.hosts")
local mime_types = require("lib.mime_types")

local fn same(actual, expected)
	assert(actual == expected, $"expected {tostring(expected)}, got {tostring(actual)}")
end

local catbox = hosts.host_for({ host = "catbox" })
same(catbox.url, "https://catbox.moe/user/api.php")
same(catbox.file_field, "fileToUpload")
same(catbox.fields.reqtype, "fileupload")

local litterbox = hosts.host_for({ host = "litterbox", litterbox_expiry = "72h" })
same(litterbox.url, "https://litterbox.catbox.moe/resources/internals/api.php")
same(litterbox.fields.time, "72h")

same(hosts.host_for({ host = "custom", custom_url = "" }), nil)
same(hosts.host_for({ host = "custom", custom_url = "http://insecure.test/upload" }), nil)

local custom = hosts.host_for({
	host = "custom",
	custom_url = " https://files.test/upload ",
	custom_file_field = "",
	custom_fields = "expires=1d\nbroken\n=empty\nname = a=b",
	custom_headers = "Authorization: Bearer token: x\n\n",
	custom_response = "json",
	custom_json_path = "files.0.url",
})
same(custom.url, "https://files.test/upload")
same(custom.file_field, "file")
same(custom.fields.expires, "1d")
same(custom.fields.name, "a=b")
same(custom.fields.broken, nil)
same(custom.headers.Authorization, "Bearer token: x")
same(custom.response, "json")

same(hosts.read_link(" https://files.catbox.moe/abc.png \n", catbox), "https://files.catbox.moe/abc.png")
same(hosts.read_link("<html>error</html>", catbox), nil)
same(hosts.read_link('{"files":[{"url":"https://files.test/a.png"}]}', custom), "https://files.test/a.png")
same(hosts.read_link("not json", custom), nil)
same(hosts.read_link('{"files":[{"url":42}]}', custom), nil)

same(mime_types.of("clip.MOV"), "video/quicktime")
same(mime_types.of("archive.tar.gz"), "application/octet-stream")
same(mime_types.of("noextension"), "application/octet-stream")

print("custom-upload-hosts tests passed")
