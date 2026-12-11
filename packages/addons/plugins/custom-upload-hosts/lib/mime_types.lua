local M = {}

M.TYPES = {
	png = "image/png",
	jpg = "image/jpeg",
	jpeg = "image/jpeg",
	gif = "image/gif",
	webp = "image/webp",
	heic = "image/heic",
	mp4 = "video/mp4",
	mov = "video/quicktime",
	webm = "video/webm",
	mp3 = "audio/mpeg",
	m4a = "audio/mp4",
	ogg = "audio/ogg",
	pdf = "application/pdf",
	txt = "text/plain",
	zip = "application/zip",
}

M.EXTENSIONS = {
	"png", "jpg", "jpeg", "gif", "webp", "heic", "mp4", "mov", "webm", "mp3", "m4a", "ogg", "pdf", "txt", "zip",
}

function M.of(filename)
	local extension = tostring(filename or ""):match("%.([^.]+)$")
	return M.TYPES[extension and extension:lower() or ""] or "application/octet-stream"
end

return M
