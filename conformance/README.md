# Conformance fixtures

This folder holds the PHP parity oracle for `laravel-rust-ogm` (and follower ports such as
`laravel-go-ogm`), pinned to `ruudvdd/ogm@0.2.0`.

## Layout

- `php/`: Composer project pinning `ruudvdd/ogm` and `generate.php` runner.
- `cases/`: Input cases grouped by behaviour (`validate.json`, `generate.json`).
- `fixtures/`: Generated PHP outputs with provenance headers. Never edit by hand.

## Fixture count rule

`[fixtures] count` in `parity.toml` is the total number of entries across all `cases` arrays in
`conformance/fixtures/*.json` (`33` in `validate.json` + `22` in `generate.json` = `55`).

## Randomness

`generate.php` seeds PHP's `mt_rand` with the case's `seed` so the fixtures are deterministic. The port
does not use that sequence: it draws its own random digits. For a prefix shorter than 10 digits the
random digits of the two outputs are therefore unrelated: they can be the same only by chance, and those
cases are never compared digit for digit. Each output, PHP's and the port's, must have the right prefix
and shape and pass the mod-97 check on its own. A 10-digit prefix leaves nothing random, so those cases
are compared byte for byte.

## Lock file

`php/composer.lock` omits the upstream package's author metadata, because this repository holds no
personal names or email addresses. Composer installs from it unchanged. After `composer update`, remove the
`authors` block of each package again.

## Regenerating

```sh
scripts/kit parity regenerate
scripts/kit parity check
```
