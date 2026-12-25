local CLEANED = {
	{ "see https://example.com/a?utm_source=x&id=7&fbclid=y", "see https://example.com/a?id=7" },
	{ "https://www.linkedin.com/in/a?trk=mail&id=7", "https://www.linkedin.com/in/a?id=7" },
	{ "https://example.com/a?_hsenc=mail&id=7", "https://example.com/a?id=7" },
	{ "https://example.com/a?aff_platform=share&id=7", "https://example.com/a?id=7" },
	{ "https://www.bing.com/search?cvid=1&q=astral", "https://www.bing.com/search?q=astral" },
	{ "https://m.aliexpress.com/item?algo_expid=1&id=7", "https://m.aliexpress.com/item?id=7" },
	{ "https://www.google.com/search?gs_lcp=1&q=astral", "https://www.google.com/search?q=astral" },
	{ "https://www.amazon.de/b?node=1&ref_=nav", "https://www.amazon.de/b?node=1" },
	{ "https://www.amazon.de/dp/1?pd_rd_w=a&th=1", "https://www.amazon.de/dp/1?th=1" },
	{ "https://youtu.be/abc?si=123&t=4", "https://youtu.be/abc?t=4" },
	{ "https://example.com/?si=123", "https://example.com/?si=123" },
	{ "(https://Example.com/Path).", "(https://Example.com/Path)." },
	{ "no links here", "no links here" },
}

for _, case in ipairs(CLEANED) do
	assert(phone.send(case[1]):wait().status == 200)
	assert(phone.sent().content == case[2], $"{case[1]} became {phone.sent().content}")
end
