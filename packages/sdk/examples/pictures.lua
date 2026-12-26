local DOT = astral.base64.decode(
	"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="
)
local LOGO = "https://example.com/logo.png"

local uri = astral.images.from_png(DOT)
astral.log($"shown as {uri}")
astral.ui.copy_image(DOT)
astral.image.pixels(DOT, 8, fn(pixels)
	astral.log(pixels and $"{pixels.width} pixels wide" or "not a picture")
end)

astral.images.prefetch(LOGO)
astral.images.pin(LOGO)
astral.images.unpin(LOGO)
astral.log(astral.images.cached(LOGO) and "ready" or "still loading")

astral.settings.button("edit", "Edit the logo", fn()
	astral.media.edit(LOGO, |saved| -> astral.log(saved and "saved" or "not saved"))
end)
