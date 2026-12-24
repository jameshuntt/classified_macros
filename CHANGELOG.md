# Changelog

## 0.1.2 (unreleased)

- `#[classified(crate = path)]` on the struct, for a `classified` that has another name.
- All mistakes of one struct are reported together, and an attribute that says nothing or stands in
  the wrong place is refused: `#[classified(public)]` on the struct, `#[classified]` and
  `#[classified()]` on a field, and `public` twice. The first and the third were accepted and did
  nothing; **a struct that has one of them no longer compiles**.
- A field type without `Zeroize`, or a public one without `Debug`, is what the compiler points at. It
  pointed at the field's name, or at the derive.
- A field `r#type` prints as `type`, as `derive(Debug)` prints it.
- The derive works in a module that has its own `FnOnce`, and on a struct with a lifetime `'view`.
