# Development

Run in debug:
```bash
cargo run
```
Run the tests:
```bash
cargo test
```
Run benchmarks (release recommended):
```bash
cargo build --release
./target/release/bench_tcp --mode get --conns 32 --duration 5 --keys 5000
```
