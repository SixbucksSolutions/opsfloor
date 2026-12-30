//! Builds the program anew when a file of the page comes or goes. The library that puts them into the program notices only a change
//! in a file that it knows already.

/// Without the page's build Cargo finds nothing there, and builds this crate each time. It is a small one.
fn main() {
    println!("cargo::rerun-if-changed=../../web/dist");
}
