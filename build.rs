use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    // Passes the ESP-IDF build settings (linker arguments, cfg flags) from esp-idf-sys to this crate
    embuild::espidf::sysenv::output();

    // The clock starts from the build time when the chip has lost the time
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    println!("cargo:rustc-env=BUILD_UTC={now}");
}
