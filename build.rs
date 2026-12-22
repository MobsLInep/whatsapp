fn main() {
    // libcef.so ships next to the executable.
    println!("cargo::rustc-link-arg-bins=-Wl,-rpath,$ORIGIN");
    // notify.rs overrides this libdbus function for the engine.
    println!("cargo::rustc-link-arg-bins=-Wl,--export-dynamic-symbol=dbus_connection_send_with_reply");
    println!("cargo::rerun-if-changed=build.rs");
}
