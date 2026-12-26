fn main() {
    let path = std::env::args().nth(1).expect("an .ipa");
    let file = std::fs::File::open(path).expect("a file");
    println!(
        "{:#?}",
        astral_signed_app::inspect(file, astral_signed_app::inspect::now())
    );
}
