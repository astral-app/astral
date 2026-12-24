use astral_lua::codecs::canvas::Canvas;
use astral_lua::codecs::xml::{Mode, Node, Tag, parse};

const ROUNDS: usize = 20_000;

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, limit: usize) -> usize {
        self.next() as usize % limit
    }

    fn pick<'l, T>(&mut self, list: &'l [T]) -> &'l T {
        &list[self.below(list.len())]
    }

    fn changed(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut bytes = bytes.to_vec();

        for _ in 0..=self.below(4) {
            let at = self.below(bytes.len());

            match self.below(3) {
                0 => bytes[at] = self.next() as u8,
                1 => bytes[at] = *self.pick(&[0, 1, 0x7F, 0x80, 0xFF]),
                _ => bytes.truncate(at.max(1)),
            }
        }

        bytes
    }
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    let mut sum = flate2::Crc::new();
    sum.update(kind);
    sum.update(data);
    out.extend((data.len() as u32).to_be_bytes());
    out.extend(kind);
    out.extend(data);
    out.extend(sum.sum().to_be_bytes());
}

fn png(width: u32, height: u32, color_type: u8, lines: &[u8]) -> Vec<u8> {
    let mut packed = Vec::new();
    std::io::Read::read_to_end(
        &mut flate2::read::ZlibEncoder::new(lines, flate2::Compression::fast()),
        &mut packed,
    )
    .unwrap();
    let mut header = Vec::new();
    header.extend(width.to_be_bytes());
    header.extend(height.to_be_bytes());
    header.extend([8, color_type, 0, 0, 0]);

    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"PLTE", &[1, 2, 3, 4, 5, 6]);
    chunk(&mut out, b"IDAT", &packed);
    chunk(&mut out, b"IEND", &[]);
    out
}

fn check(canvas: Option<Canvas>) {
    if let Some(canvas) = canvas {
        assert!(canvas.width > 0 && canvas.height > 0);
        assert_eq!(canvas.pixels.len(), canvas.width * canvas.height);
    }
}

#[test]
fn a_picture_without_pixels_is_refused_before_it_takes_memory() {
    assert_eq!(Canvas::from_png(&png(0, u32::MAX, 2, &[])), None);
    assert_eq!(Canvas::from_png(&png(u32::MAX, 0, 2, &[])), None);
    assert_eq!(Canvas::from_png(&png(4096, 4096, 2, &[0; 64])), None);
    assert!(Canvas::new(0, usize::MAX).is_err());
    assert!(Canvas::new(usize::MAX, 0).is_err());

    let mut bitmap = Canvas::new(2, 2).unwrap().to_bmp();
    bitmap[18..22].copy_from_slice(&0u32.to_le_bytes());
    bitmap[22..26].copy_from_slice(&i32::MAX.to_le_bytes());
    assert_eq!(Canvas::from_bmp(&bitmap), None);
}

#[test]
fn pictures_are_read_back_as_written() {
    let mut random = Random(7);

    for _ in 0..200 {
        let mut canvas = Canvas::new(1 + random.below(20), 1 + random.below(20)).unwrap();

        for pixel in &mut canvas.pixels {
            *pixel = [
                random.next() as u8,
                random.next() as u8,
                random.next() as u8,
            ];
        }

        assert_eq!(
            Canvas::from_png(&canvas.to_png(6).unwrap()).as_ref(),
            Some(&canvas)
        );
        assert_eq!(Canvas::from_bmp(&canvas.to_bmp()), Some(canvas));
    }
}

#[test]
fn random_pictures_are_read_or_refused() {
    let mut random = Random(1);
    let bitmap = Canvas::new(5, 3).unwrap().to_bmp();
    let mut small = bitmap.clone();
    small[28] = 4;

    for _ in 0..ROUNDS {
        let changed = random.changed(&bitmap);
        check(Canvas::from_bmp(&changed));
        let changed = random.changed(&small);
        check(Canvas::from_bmp(&changed));

        let size = |random: &mut Random| match random.below(8) {
            0 => *random.pick(&[0, 1 << 24, 1 << 31, u32::MAX]),
            _ => random.below(6) as u32,
        };

        let (width, height) = (size(&mut random), size(&mut random));
        let lines: Vec<u8> = (0..random.below(120))
            .map(|_| random.below(6) as u8)
            .collect();
        let picture = png(width, height, *random.pick(&[2, 3, 3, 6]), &lines);
        check(Canvas::from_png(&picture));
        let changed = random.changed(&picture);
        check(Canvas::from_png(&changed));
    }
}

fn tags(tag: &Tag) -> usize {
    let inside: usize = tag
        .children
        .iter()
        .map(|child| match child {
            Node::Tag(tag) => tags(tag),
            Node::Text(_) => 0,
        })
        .sum();

    inside + 1
}

#[test]
fn random_xml_is_read_or_refused() {
    const PARTS: [&str; 24] = [
        "<",
        ">",
        "/",
        "</",
        "/>",
        "a",
        "b",
        " ",
        "\n",
        "\t",
        "=",
        "\"",
        "'",
        "<!--",
        "-->",
        "<a",
        "<b>",
        "</b>",
        "</a",
        "<![CDATA[",
        "]]>",
        "&lt;",
        "<?xml",
        "\u{e9}",
    ];

    let mut random = Random(3);

    for _ in 0..ROUNDS {
        let text: String = (0..random.below(40))
            .map(|_| *random.pick(&PARTS))
            .collect();

        for mode in [Mode::Xml, Mode::Lax, Mode::Html] {
            if let Ok(root) = parse(text.as_bytes(), mode) {
                assert!(tags(&root) <= text.len() + 1, "{text:?}");
            }
        }
    }
}

fn children(text: &str) -> Vec<Node> {
    parse(text.as_bytes(), Mode::Xml).unwrap().children
}

fn text(text: &str) -> Node {
    Node::Text(text.as_bytes().to_vec())
}

#[test]
fn comments_in_xml_are_left_out() {
    assert_eq!(children("<a><!-- <b>old</b> --></a>"), []);
    assert_eq!(children("<a>one<!-- two -->three</a>"), [text("onethree")]);
    assert_eq!(children("<a><!-- unfinished <b/>"), []);
    assert_eq!(children("<!-- first --><a>x</a><!-- last -->"), [text("x")]);
    assert_eq!(children("<a> <!-- - -- > --> <b/></a>").len(), 1);
}

#[test]
fn xml_tags_may_be_written_over_several_lines() {
    let written = "<a\n\tone='1'\n\ttwo = \"2\"\n>\n<b\n/>\n</a\n>";
    let root = parse(written.as_bytes(), Mode::Xml).unwrap();
    let pair = |name: &str, value: &str| (name.as_bytes().to_vec(), value.as_bytes().to_vec());

    assert_eq!(root.name, b"a");
    assert_eq!(root.attributes, [pair("one", "1"), pair("two", "2")]);
    assert_eq!(
        root.children,
        [Node::Tag(Tag {
            name: b"b".to_vec(),
            ..Tag::default()
        })]
    );
}
