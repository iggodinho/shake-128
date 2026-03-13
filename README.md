# SHAKE128 – FIPS 202

This code implements SHAKE128 function, following the FIPS 202 standard.

## Build

```bash
cargo build --release
```

## Usage
The program reads binary data from standard input and takes one command-line argument: the number of bytes to output.

```bash
cargo run --release -- <num_bytes> < <input_file>
```

### Example
```bash
cargo run --release -- 32 < /dev/null
cargo run --release -- 32 < ./short-text.txt
```

