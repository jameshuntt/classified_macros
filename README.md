<!-- readme 1: written by `crate-package-standard readme generate --write`; change what it is made from, not this file -->
# classified_macros

`#[derive(Classified)]` for the [`classified`](https://crates.io/crates/classified) crate.

| | |
| --- | --- |
| Kind | procedural macro |
| Version | 0.1.1 |
| Minimum Rust | 1.70 |
| Unsafe code | forbidden: `#![forbid(unsafe_code)]` |
| Dependencies | `proc-macro2`, `quote`, `syn` |
| Categories | cryptography, development-tools::procedural-macro-helpers |
| Documentation | <https://docs.rs/classified_macros> |

## Use

Depend on `classified`, not on this package.

```toml
[dependencies]
classified = "0.2.1"
```

## Example

`examples/derive.rs` of `classified`:

```rust,ignore
//! A struct of secrets becomes a container with `#[derive(Classified)]`.
//!
//! cargo run --example derive --features derive

use classified::Classified;

#[derive(Classified)]
pub struct Credentials {
    username: String,
    password: String,
    #[classified(public)]
    realm: String,
}

fn main() {
    let creds = Credentials { username: "james".into(), password: "hunter2".into(), realm: "archive".into() };

    // secret fields are redacted, the public one is shown
    println!("{creds:?}");

    // every field is reachable inside expose, through a generated view
    let header = creds.expose(|view| format!("{}@{}:{}", view.username, view.realm, "*".repeat(view.password.len())));
    println!("{header}");
    // username and password are zeroized when `creds` drops
}
```

`cargo run --example derive --features derive` in `classified` prints:

```text
Credentials { username: [REDACTED], password: [REDACTED], realm: "archive" }
james@archive:*******
```

## Public items

| Kind | Names |
| --- | --- |
| Derive macros | `Classified` |

## Guarantees

| Guarantee | Held by |
| --- | --- |
| Every mistake of one struct is reported, each at its place. | `src/lib.rs::tests::every_mistake_of_one_struct_is_reported` |
| Only a struct with named fields is accepted. | `src/lib.rs::tests::only_a_struct_with_named_fields_is_accepted` |

## Limitations

- Each secret field's type must implement `zeroize::Zeroize`; in a generic struct the bound stands on the struct.

## Documents

- [CHANGELOG.md](CHANGELOG.md)
- [GUIDE.md](GUIDE.md): Guide to classified_macros

## License

MIT OR Apache-2.0: [LICENSE-APACHE](LICENSE-APACHE), [LICENSE-MIT](LICENSE-MIT)
