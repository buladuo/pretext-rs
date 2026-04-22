fn main() {
    println!("pretext-rs: use this crate as a library. Run `cargo test` for the ported suite.");
}

#[cfg(test)]
mod tests {
    #[test]
    fn binary_entry_runs() {
        super::main();
    }
}
