fn main() {
    // rust-embed needs app/dist/ to exist; without a built dashboard the server serves its fallback page
    let _ = std::fs::create_dir_all("app/dist");
}
