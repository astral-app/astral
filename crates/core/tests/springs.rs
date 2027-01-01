use astral_core::wire::format::{MAX_SPANS, Span, find_words, wire_scan};
use astral_core::wire::out::{Out, PropertyOut};

use astral_core::wire::springs::{
    Binding, Channel, Drag, Level, Refusal, Spring, animate, animate_from, drag, observe, program,
    reset, set_words, spring_words, stop_drag, take_batch, trailer_of, worklet_hash,
};

use astral_core::wire::tag::Op;

const WORKLET: u16 = 733;
const MAGIC: u32 = 0x9524_55ed;
const TRAILER: [u32; 4] = [0, 0x3f80_0000, 0x42c8_0000, 0x4120_0000];
const NATIVE: i32 = 10;
const PLAIN: i32 = 11;

fn native_program() -> Vec<u32> {
    let mut words = vec![MAGIC, 1, 7, 0, 75, 75, 75, 75];
    words.extend(TRAILER);
    words
}

fn bytes_of(out: Out) -> Vec<u8> {
    let bytes = out.to_vec();
    out.discard();
    bytes
}

fn phoenix_batch() -> Vec<u8> {
    let mut out = Out::batch();
    out.create(NATIVE, b"view", 1);
    out.prop_words(WORKLET, &native_program());
    out.create(PLAIN, b"view", 0);
    bytes_of(out)
}

fn scan(bytes: &[u8]) -> Vec<Span> {
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    spans.truncate(count);
    spans
}

fn shared_values(bytes: &[u8], spans: &[Span]) -> Vec<u32> {
    let span = spans
        .iter()
        .find(|span| span.op == Op::SharedValues)
        .expect("a SharedValues op");
    let length = span.child_count as usize * 4;

    bytes[span.children..span.children + length]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect()
}

#[test]
fn a_worklet_program_binds_each_channel_to_its_slot_and_keeps_phoenixs_trailer() {
    let words = program(
        &[
            Binding::new(Channel::Opacity, vec![65_535], Level::Number(1.0)),
            Binding::new(Channel::Scale, vec![65_534], Level::Number(1.0)),
        ],
        &TRAILER,
    );

    assert_eq!(&words[..2], &[MAGIC, 2]);
    assert_eq!(&words[2..8], &[7, 0, 65_535, 65_535, 65_535, 65_535]);
    assert_eq!(&words[8..14], &[3, 0, 65_534, 65_534, 65_534, 65_534]);
    assert_eq!(&words[14..], &TRAILER);
    assert_eq!(trailer_of(&words), Some(&TRAILER[..]));
    assert_eq!(trailer_of(&[1, 2, 3]), None);
}

#[test]
fn a_drag_program_names_the_native_worklet_and_its_inputs() {
    let drag = Drag {
        points: vec![[0.0, 0.0], [120.0, 40.0]],
        bounds: [0.0, 0.0, 120.0, 40.0],
        momentum: 0.25,
        spring: Spring::PHOENIX,
    };
    let words = drag.program([7, 8]);

    assert_eq!(
        worklet_hash("libdiscord_worklets::builtin::sampled"),
        0x8f57_bba9
    );
    assert_eq!(&words[..4], &[0x11de_3390, 7, 8, 2]);
    assert_eq!(f32::from_bits(words[6]), 120.0);
    assert_eq!(f32::from_bits(words[10]), 120.0);
    assert_eq!(f32::from_bits(words[13]), 300.0);
    assert_eq!(f32::from_bits(words[18]), 0.25);
    assert_eq!(&words[19..], &[0, 0, 0]);
}

#[test]
fn stopping_a_drag_springs_the_view_back_to_its_place() {
    reset();
    let phoenix = phoenix_batch();
    observe(&phoenix, &scan(&phoenix), WORKLET);
    let snapping = Drag {
        points: vec![[0.0, 0.0], [120.0, 40.0]],
        bounds: [0.0, 0.0, 120.0, 40.0],
        momentum: 0.25,
        spring: Spring::PHOENIX,
    };
    assert_eq!(drag(PLAIN, &snapping), Ok(()));
    let started = bytes_of(take_batch(WORKLET).expect("the drag"));
    let slots: Vec<i32> = shared_values(&started, &scan(&started))
        .chunks_exact(set_words(0, 0.0).len())
        .take(2)
        .map(|command| command[1] as i32)
        .collect();

    stop_drag(PLAIN);

    let stopped = bytes_of(take_batch(WORKLET).expect("the stop"));
    let home: Vec<u32> = slots
        .iter()
        .flat_map(|slot| spring_words(*slot, 0.0, Spring::PHOENIX))
        .collect();
    assert_eq!(shared_values(&stopped, &scan(&stopped)), home);
}

#[test]
fn spring_commands_carry_the_target_and_the_spring() {
    let words = spring_words(65_535, 0.5, Spring::PHOENIX);

    assert_eq!(&words[..5], &[2, 65_535, 0, 7, 2]);
    assert_eq!(f32::from_bits(words[5]), 0.5);
    assert_eq!(f32::from_bits(words[6]), 1.0);
    assert_eq!(f32::from_bits(words[7]), 300.0);
    assert_eq!(f32::from_bits(words[8]), 27.0);
    assert_eq!(set_words(3, 1.0), [8, 3, 1.0f32.to_bits()]);
}

#[test]
fn animate_binds_a_plain_view_and_springs_it_after_phoenix_sends_a_program() {
    reset();
    assert_eq!(
        animate(PLAIN, &[(Channel::Opacity, 0.0)], Spring::PHOENIX),
        Err(Refusal::NoTrailer)
    );

    let phoenix = phoenix_batch();
    observe(&phoenix, &scan(&phoenix), WORKLET);

    assert_eq!(
        animate(NATIVE, &[(Channel::Opacity, 0.0)], Spring::PHOENIX),
        Err(Refusal::NativeWorklet)
    );
    assert_eq!(
        animate(
            PLAIN,
            &[(Channel::Opacity, 0.25), (Channel::TranslateY, 40.0)],
            Spring::PHOENIX
        ),
        Ok(())
    );

    let batch = bytes_of(take_batch(WORKLET).expect("a batch"));
    let spans = scan(&batch);
    let update = spans
        .iter()
        .find(|span| span.op == Op::Update)
        .expect("the worklet update");
    let words = find_words(&batch, update, WORKLET).expect("worklet words");

    assert_eq!(update.id, PLAIN);
    assert_eq!(&words[..2], &[MAGIC, 2]);
    assert_eq!(trailer_of(&words), Some(&TRAILER[..]));

    let commands = shared_values(&batch, &spans);
    let opacity = words[4] as i32;
    let translate = words[10] as i32;
    let mut expected = Vec::new();
    expected.extend(set_words(opacity, 1.0));
    expected.extend(set_words(translate, 0.0));
    expected.extend(spring_words(opacity, 0.25, Spring::PHOENIX));
    expected.extend(spring_words(translate, 40.0, Spring::PHOENIX));
    assert_eq!(commands, expected);
    assert!(take_batch(WORKLET).is_none());

    assert_eq!(
        animate(PLAIN, &[(Channel::Opacity, 1.0)], Spring::PHOENIX),
        Ok(())
    );
    let again = bytes_of(take_batch(WORKLET).expect("a second batch"));
    let again_spans = scan(&again);
    assert!(again_spans.iter().all(|span| span.op != Op::Update));
    assert_eq!(
        shared_values(&again, &again_spans),
        spring_words(opacity, 1.0, Spring::PHOENIX)
    );

    let mut removal = Out::batch();
    removal.remove(&[PLAIN]);
    let removal = bytes_of(removal);
    observe(&removal, &scan(&removal), WORKLET);
    let released = bytes_of(take_batch(WORKLET).expect("a release batch"));
    let mut releases = shared_values(&released, &scan(&released));
    releases.sort_unstable();
    let mut wanted = vec![9, 9, opacity as u32, translate as u32];
    wanted.sort_unstable();
    assert_eq!(releases, wanted);

    let mut entering = Out::batch();
    entering.create(PLAIN + 1, b"view", 0);
    let entering = bytes_of(entering);
    observe(&entering, &scan(&entering), WORKLET);
    assert_eq!(
        animate_from(
            PLAIN + 1,
            &[(Channel::Opacity, 0.0), (Channel::Scale, 0.9)],
            &[(Channel::Opacity, 1.0), (Channel::Scale, 1.0)],
            Spring::PHOENIX
        ),
        Ok(())
    );
    let entered = bytes_of(take_batch(WORKLET).expect("an entrance batch"));
    let entered_spans = scan(&entered);
    let entrance = entered_spans
        .iter()
        .find(|span| span.op == Op::Update && span.id == PLAIN + 1)
        .expect("the entrance update");
    let entrance_words = find_words(&entered, entrance, WORKLET).expect("entrance words");
    let (fade, grow) = (entrance_words[4] as i32, entrance_words[10] as i32);
    let mut entrance_commands = Vec::new();
    entrance_commands.extend(set_words(fade, 0.0));
    entrance_commands.extend(set_words(grow, 0.9));
    entrance_commands.extend(spring_words(fade, 1.0, Spring::PHOENIX));
    entrance_commands.extend(spring_words(grow, 1.0, Spring::PHOENIX));
    assert_eq!(shared_values(&entered, &entered_spans), entrance_commands);

    let red = Level::Color(0xffff_0000);
    let blue = Level::Color(0xff00_00ff);
    assert_eq!(
        animate(PLAIN + 1, &[(Channel::Background, blue)], Spring::PHOENIX),
        Err(Refusal::NoStart)
    );
    assert_eq!(
        animate_from(
            PLAIN + 1,
            &[(Channel::Background, red)],
            &[(Channel::Background, blue)],
            Spring::PHOENIX
        ),
        Ok(())
    );
    let painted = bytes_of(take_batch(WORKLET).expect("a colour batch"));
    let painted_spans = scan(&painted);
    let update = painted_spans
        .iter()
        .find(|span| span.op == Op::Update)
        .expect("the colour update");
    let words = find_words(&painted, update, WORKLET).expect("colour words");
    let slots: Vec<i32> = words[16..20].iter().map(|slot| *slot as i32).collect();
    assert_eq!(&words[14..16], &[8, 1]);
    let mut colour_commands = Vec::new();
    for (slot, value) in slots.iter().zip([255.0, 255.0, 0.0, 0.0]) {
        colour_commands.extend(set_words(*slot, value));
    }
    for (slot, value) in slots.iter().zip([255.0, 0.0, 0.0, 255.0]) {
        colour_commands.extend(spring_words(*slot, value, Spring::PHOENIX));
    }
    assert_eq!(shared_values(&painted, &painted_spans), colour_commands);
    reset();
}

#[test]
fn animated_colours_read_hex_the_way_plugins_write_it() {
    use astral_core::lua::host::ui::plugin_hex;

    assert_eq!(plugin_hex("#F0A"), Some(0xFFFF_00AA));
    assert_eq!(plugin_hex("#5865F2"), Some(0xFF58_65F2));
    assert_eq!(plugin_hex("#805865F2"), Some(0x8058_65F2));
    assert_eq!(plugin_hex("blurple"), None);
}
