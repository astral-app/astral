use astral_lua::api::Mode;
use astral_lua::codecs::canvas::{Canvas, open_canvas};
use astral_lua::codecs::url::parse;
use astral_lua::codecs::xml::open_xml;
use astral_lua::handle::OwnedLua;
use astral_lua::libraries;

fn run(script: &str) -> String {
    let mut lua = OwnedLua::new();
    lua.open_libraries(&libraries::STANDARD);
    lua.open_libraries(&[("xml", open_xml), ("canvas", open_canvas)]);
    let succeeded = lua.load(script.as_bytes(), "=codecs", Mode::Text) && lua.pcall(0, 1);
    let message = lua.display(-1);
    assert!(succeeded, "{message}");

    message
}

#[test]
fn an_address_ends_its_host_at_the_first_of_path_query_and_fragment() {
    let query = parse(b"https://astral.llc?next=/a/b#top");
    assert_eq!((query.host, query.path), (&b"astral.llc"[..], &b""[..]));
    assert_eq!(
        (query.query, query.fragment),
        (&b"next=/a/b"[..], &b"top"[..])
    );

    let fragment = parse(b"https://astral.llc:80#a?b/c@d");
    assert_eq!((fragment.host, fragment.port), (&b"astral.llc"[..], 80));
    assert_eq!(
        (fragment.query, fragment.fragment),
        (&b""[..], &b"a?b/c@d"[..])
    );
}

#[test]
fn an_address_may_hold_an_ipv6_host() {
    let address = parse(b"http://me@[2001:db8::1]:8080/a");
    assert_eq!(
        (address.user, address.host),
        (&b"me"[..], &b"[2001:db8::1]"[..])
    );
    assert_eq!((address.port, address.path), (8080, &b"/a"[..]));

    let bare = parse(b"http://[::1]/a:b");
    assert_eq!(
        (bare.host, bare.port, bare.path),
        (&b"[::1]"[..], 0, &b"/a:b"[..])
    );
}

#[test]
fn a_path_with_a_colon_is_not_a_scheme() {
    let relative = parse(b"astral.llc/a:b");
    assert_eq!(
        (relative.scheme, relative.host),
        (&b""[..], &b"astral.llc"[..])
    );
    assert_eq!(relative.path, b"/a:b");
}

#[test]
fn a_bitmap_is_written_as_other_programs_read_it() {
    let mut canvas = Canvas::new(3, 2).unwrap();
    canvas.pixels[0] = [1, 2, 3];
    canvas.pixels[3] = [4, 5, 6];
    let bitmap = canvas.to_bmp();

    assert_eq!(bitmap.len(), 54 + 12 * 2);
    assert_eq!(bitmap[2..6], (bitmap.len() as u32).to_le_bytes());
    assert_eq!(bitmap[34..38], 24u32.to_le_bytes());
    assert_eq!(bitmap[54..57], [3, 2, 1]);
    assert_eq!(bitmap[66..69], [6, 5, 4]);
    assert_eq!(Canvas::from_bmp(&bitmap), Some(canvas));
}

#[test]
fn a_bitmap_with_another_depth_is_not_read_as_noise() {
    let mut bitmap = Canvas::new(2, 2).unwrap().to_bmp();
    bitmap[28] = 32;
    assert_eq!(Canvas::from_bmp(&bitmap), None);
}

#[test]
fn xml_text_is_unescaped_once() {
    assert_eq!(
        run(
            "return xml.decode('<a>&amp;lt; &quot;&apos;&#65;&#x42; &no; & &#xD800;</a>').children[1]"
        ),
        "&lt; \"'AB &no; & &#xD800;"
    );
    assert_eq!(
        run("return xml.decode('<a>1 &lt; 2<![CDATA[ &lt;b> ]]>&gt;</a>').children[1]"),
        "1 < 2 &lt;b> >"
    );
    assert_eq!(
        run("return xml.decode('<a b=\"x &amp; &quot;y&quot;\"/>').attributes.b"),
        "x & \"y\""
    );
}

#[test]
fn xml_keeps_what_was_put_in() {
    assert_eq!(
        run(r#"
            local text, value = "a &lt; <b> & \"c\" 'd'", "\"'<>&amp;"
            local written = xml.encode({ tag = "a", attributes = { b = value }, children = { text } })
            local read = xml.decode(written)
            assert(read.children[1] == text, written)
            assert(read.attributes.b == value, written)
            return written
        "#),
        "<a b=\"&quot;'&lt;&gt;&amp;amp;\">a &amp;lt; &lt;b&gt; &amp; \"c\" 'd'</a>"
    );
}
