fn main() {
    println!("cargo:rerun-if-changed=star.obj");
    println!(
        "cargo:rustc-link-arg={}",
        std::env::current_dir().unwrap().join("star.obj").display()
    );
}
