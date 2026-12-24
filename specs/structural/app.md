# Application

The application is the program that displays the island and the panel. It relies on the [design system](../../design-system/README.md).

## Decisions

- **D1.** The application shall be written in Rust. Verification: Review.
- **D2.** The application shall be the `notch` crate, in the folder `app/`. Verification: Review.
- **D3.** The application shall be drawn with Slint, through the `design-system` crate. Verification: Review.
- **D4.** The test bench shall be the tests of the `notch` crate, run by `cargo test`. Verification: Review.
- **D5.** The application shall have two versions: the development version, compiled with the `dev` profile of Cargo, and the production version, compiled with its `release` profile. Verification: Review.

## Function

### Rules

- **F1.** If the application starts while another instance of the same version runs, then the application shall stop without displaying anything. Verification: T1.

## Tests

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | F1 | Another instance of the same version of the application runs | Start the application | The application stops without displaying anything |
