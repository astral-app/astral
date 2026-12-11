use std::io::Read;

use astral_core::network::multipart::{self, Part};
use serde_json::json;

#[test]
fn encodes_fields_before_the_file_and_quotes_names() {
    let (head, tail) = multipart::encode(
        "b",
        &[("reqtype".to_owned(), "fileupload".to_owned())],
        &Part {
            field: "fileToUpload",
            filename: "a \"b\".png",
            content_type: "image/png\r\nX: y",
        },
    );

    assert_eq!(
        String::from_utf8(head).unwrap(),
        "--b\r\nContent-Disposition: form-data; name=\"reqtype\"\r\n\r\nfileupload\r\n--b\r\nContent-Disposition: form-data; name=\"fileToUpload\"; filename=\"a %22b%22.png\"\r\nContent-Type: image/pngX: y\r\n\r\n"
    );
    assert_eq!(String::from_utf8(tail).unwrap(), "\r\n--b--\r\n");
}

#[test]
fn streams_the_file_between_head_and_tail_with_an_exact_length() {
    let path = crate::support::work("multipart").join("file.bin");
    std::fs::write(&path, b"PNGDATA").unwrap();
    let form = multipart::from_options(&json!({
        "fields": { "time": "24h" },
        "file": { "field": "f", "name": "x.png", "type": "image/png", "path": path.to_string_lossy() }
    }))
    .unwrap();
    let length = form.length;
    assert!(
        form.content_type
            .starts_with("multipart/form-data; boundary=astral-")
    );
    let mut body = Vec::new();
    form.reader().unwrap().read_to_end(&mut body).unwrap();

    assert_eq!(body.len() as u64, length);
    let text = String::from_utf8(body).unwrap();
    assert!(text.contains("name=\"time\"\r\n\r\n24h\r\n"));
    assert!(
        text.contains("filename=\"x.png\"\r\nContent-Type: image/png\r\n\r\nPNGDATA\r\n--astral-")
    );
    assert!(text.ends_with("--\r\n"));
}

#[test]
fn refuses_a_missing_file() {
    assert!(
        multipart::from_options(
            &json!({ "file": { "field": "f", "name": "x", "path": "/nonexistent/astral" } })
        )
        .is_err()
    );
}
