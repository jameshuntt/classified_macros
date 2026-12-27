# What `#[derive(Classified)]` follows

No standard governs it. This page is its specification.

For a struct `Name` with named fields the derive writes:

1. `struct NameView<'view>` with the visibility of `Name` and a `pub` reference to each field.
2. `Name::expose`, which lends a `NameView` to a closure, and the same as an impl of `classified::Expose`.
3. `Debug`, which prints `[REDACTED]` for a field and the value for a field marked `#[classified(public)]`.
4. `Drop`, which calls `zeroize` on every field that is not marked public, in the order of the fields.

`#[classified(crate = path)]` on the struct replaces the path `::classified` in all of it. Whatever cannot
be derived is an error at the place where it is written, and the errors of one struct come together. An attribute
that says nothing (`#[classified()]` on a field, `public` twice, anything but `crate` on the struct) is a warning there
and changes nothing, as in 0.1.1.

`tests/documented.rs` reads the source and this file. It fails when a public function has no line
`Standard:`, names no test, names a test that does not exist, or is missing here.

| function | follows | test |
|---|---|---|
| `derive_classified` | the four points above | `lib.rs::every_mistake_of_one_struct_is_reported`, `lib.rs::an_attribute_that_does_nothing_is_a_warning`, `lib.rs::only_a_struct_with_named_fields_is_accepted`, `lib.rs::the_crate_path_replaces_the_name_everywhere` |

What the written code does is held by the tests of the package `classified`: `tests/derive.rs`,
`tests/derive_quietly.rs`, and `tests/ui.rs` with a program for each refusal.
