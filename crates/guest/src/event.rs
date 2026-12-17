use astral_wire::tag::Tag;

const FRAME: u8 = 1;

#[derive(Clone, Debug, PartialEq)]
pub enum Payload {
    Empty,
    Text(String),
    Number(f64),
    Row(i32),
    Typed(String, i32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EventNames<'a>(pub &'a [Option<String>]);

impl EventNames<'_> {
    fn id(self, wanted: &str) -> Option<u16> {
        self.0
            .iter()
            .position(|name| name.as_deref() == Some(wanted))
            .and_then(|index| u16::try_from(index).ok())
    }

    pub fn encode(self, event: &str, view: i32, payload: &Payload) -> Option<Vec<u8>> {
        let mut frame = vec![FRAME, FRAME];
        frame.extend_from_slice(&view.to_le_bytes());
        frame.extend_from_slice(&self.id(event)?.to_le_bytes());

        match payload {
            Payload::Empty => {}
            Payload::Text(text) => {
                self.field(&mut frame, "value", Tag::String)?;
                frame.extend_from_slice(&u32::try_from(text.len()).ok()?.to_le_bytes());
                frame.extend_from_slice(text.as_bytes());
            }
            Payload::Typed(text, count) => {
                let (value, counter) = (self.id("value")?, self.id("count")?);
                frame.push(Tag::Map as u8);
                frame.extend_from_slice(&2u32.to_le_bytes());
                frame.extend_from_slice(&value.to_le_bytes());
                frame.push(Tag::String as u8);
                frame.extend_from_slice(&u32::try_from(text.len()).ok()?.to_le_bytes());
                frame.extend_from_slice(text.as_bytes());
                frame.extend_from_slice(&counter.to_le_bytes());
                frame.push(Tag::Int as u8);
                frame.extend_from_slice(&count.to_le_bytes());
            }
            Payload::Number(number) => {
                self.field(&mut frame, "value", Tag::Double)?;
                frame.extend_from_slice(&number.to_le_bytes());
            }
            Payload::Row(row) => {
                self.field(&mut frame, "index", Tag::Int)?;
                frame.extend_from_slice(&row.to_le_bytes());
            }
        }

        Some(frame)
    }

    fn field(self, frame: &mut Vec<u8>, name: &str, tag: Tag) -> Option<()> {
        let property = self.id(name)?;
        frame.push(Tag::Map as u8);
        frame.extend_from_slice(&1u32.to_le_bytes());
        frame.extend_from_slice(&property.to_le_bytes());
        frame.push(tag as u8);
        Some(())
    }
}
