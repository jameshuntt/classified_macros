# classified_macros

`#[derive(Classified)]` for the [`classified`](https://crates.io/crates/classified)
crate. Use it through `classified` with the `derive` feature:

```toml
[dependencies]
classified = { version = "0.2", features = ["derive"] }
```

```rust
use classified::Classified;

#[derive(Classified)]
pub struct Wallet {
    seed: [u8; 32],
    passphrase: String,
    #[classified(public)]
    label: String,
}

let wallet = Wallet { seed: [7; 32], passphrase: "hunter2".into(), label: "cold".into() };

// secret fields are redacted, public ones are shown
assert_eq!(format!("{wallet:?}"), r#"Wallet { seed: [REDACTED], passphrase: [REDACTED], label: "cold" }"#);

// every field is reachable inside `expose`, through a generated `WalletView<'_>`
let n = wallet.expose(|view| view.seed.len() + view.passphrase.len());
assert_eq!(n, 39);

// `seed` and `passphrase` are zeroized when `wallet` drops
```

The derive generates a `Drop` that zeroizes every secret field (each field
type must implement `zeroize::Zeroize`), a `Debug` that prints them as
`[REDACTED]`, a `<Name>View<'view>` struct borrowing each field, an inherent
`expose`, and an impl of `classified::Expose`. A field marked
`#[classified(public)]` is printed as usual and left alone on drop.

Generic structs are supported; put the `Zeroize` bound on the struct's own
generics, since a `Drop` impl cannot add bounds the struct does not have.

A `pub` struct with a field of a private type needs Rust 1.74 or newer: the view
of an older compiler may not name that type.

When `classified` has another name in your `Cargo.toml`, or comes to you through
a crate that re-exports it, name it once on the struct:

```rust,ignore
#[derive(Classified)]
#[classified(crate = secrets)]
struct Token { value: String }
```

Mistakes are reported where they are, all of one struct together:

| message | correction |
|---|---|
| ``expected `public`: a field is secret unless it is marked `#[classified(public)]` `` | `public` is the only word for a field |
| ``expected `crate = path`; `public` goes on a field`` | move the attribute from the struct to its fields |
| `` `Classified` needs a struct with named fields`` | give the fields of the tuple struct names, or use `classified_newtype!` |
| ``the trait bound `T: Zeroize` is not satisfied`` | implement `Zeroize` for the field's type, bound the type parameter, or mark the field `public` |

What the derive writes is specified in [docs/STANDARDS.md](docs/STANDARDS.md).
The programs that must not compile, with the error of each, are in the tests of
`classified` (`tests/ui`), because the derive needs that crate.

## Releasing

Bump `version` in Cargo.toml, add a dated `## <version> (YYYY-MM-DD)` entry to CHANGELOG.md, and push to
`main`. CI (.github/workflows/ci.yml) runs the tests and clippy, then publishes that version to crates.io.

## License

MIT OR Apache-2.0.
