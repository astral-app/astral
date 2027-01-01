use astral_wire::capture::decode;
use astral_wire::replay::read;
use astral_wire::summary::summarise_with_text;
use serde_json::Value;
use std::path::PathBuf;

fn summarised(batch: &[u8]) -> Option<Value> {
    serde_json::from_str(&summarise_with_text(batch).1).ok()
}

fn captured() -> Vec<Vec<u8>> {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../apps/web/screens");

    std::fs::read_dir(folder)
        .expect("the captured screens")
        .flatten()
        .filter(|file| file.path().extension().is_some_and(|kind| kind == "bin"))
        .flat_map(|file| {
            decode(&std::fs::read(file.path()).expect("a capture"))
                .expect("a screen")
                .batches
        })
        .collect()
}

#[test]
fn every_captured_batch_reads_as_its_summary_does() {
    let batches = captured();
    assert!(batches.len() > 50);

    for batch in batches.iter().step_by(4) {
        let wanted = summarised(batch);
        assert!(wanted.is_some());
        assert!(read(batch) == wanted, "a batch of {} bytes", batch.len());
    }
}

#[test]
fn a_damaged_batch_reads_as_its_summary_does() {
    let batch = captured()
        .into_iter()
        .filter(|batch| batch.len() > 4000)
        .min_by_key(Vec::len)
        .expect("a batch");

    for length in (0..batch.len()).step_by(101) {
        assert!(
            read(&batch[..length]) == summarised(&batch[..length]),
            "{length}"
        );
    }

    let mut damaged = batch.clone();

    for place in (0..batch.len()).step_by(211) {
        for value in [0, 5, 8, 11, 13, 255] {
            damaged[place] = value;
            assert!(read(&damaged) == summarised(&damaged), "{value} at {place}");
        }

        damaged[place] = batch[place];
    }
}

#[test]
fn numbers_round_as_in_a_summary() {
    for value in [
        0.0,
        -0.0,
        1.0,
        -5.0,
        999_999.0,
        1_000_000.0,
        1e300,
        0.1,
        1234.5678,
        1e-7,
        f64::NAN,
        f64::INFINITY,
        f64::MIN,
    ] {
        let mut batch = vec![1, 2];
        batch.extend(7_i32.to_le_bytes());
        batch.extend(1_u16.to_le_bytes());
        batch.extend(9_u16.to_le_bytes());
        batch.push(astral_wire::tag::Tag::Double as u8);
        batch.extend(value.to_le_bytes());
        assert_eq!(read(&batch), summarised(&batch), "{value}");
    }
}
