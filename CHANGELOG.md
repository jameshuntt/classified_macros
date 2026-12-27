# Changelog

## 0.1.2 (unreleased)

- `#[classified(crate = path)]` on the struct, for a `classified` that has another name.
- All mistakes of one struct are reported together.
- An attribute that does nothing is a warning at its place: `#[classified(public)]` on the struct, which makes no
  field public, `#[classified()]` on a field, and `public` twice. They were accepted without a word. A struct
  that has one goes on compiling and means the same.
- A field type without `Zeroize`, or a public one without `Debug`, is what the compiler points at. It
  pointed at the field's name, or at the derive.
- A field `r#type` prints as `type`, as `derive(Debug)` prints it.
- The derive works in a module that has its own `FnOnce`, and on a struct with a lifetime `'view`.
