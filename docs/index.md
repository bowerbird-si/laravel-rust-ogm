# laravel-rust-ogm

Rust port of [ruudvdd/ogm](https://github.com/ruudvdd/ogm): generate, parse and validate Belgian structured payment references (OGM/VCS).

An OGM is 12 digits: a 10-digit base and its mod-97 check, usually written `+++090/9337/55493+++`. The
crate gives you an `Ogm` type that is always valid, generators with an optional prefix, and an `OgmRule`
for Laravel for Rust validation. The core works without Laravel for Rust.

## Start

| If you want to… | Read |
| --- | --- |
| Install the package, parse, generate and validate | [Getting started](getting-started.md) |

## Cookbook

| If you want to… | Read |
| --- | --- |
| Copy tested recipes for invoice references, bank statement matching, form validation and JSON | [Cookbook](cookbook.md) |

## Reference

| If you want to… | Read |
| --- | --- |
| Look up every error variant, the check digit rules and input handling | [Troubleshooting](troubleshooting.md) |

## Migrating

| If you want to… | Read |
| --- | --- |
| Find the Rust equivalent of a PHP call, and what behaves differently | [Migrating from PHP](migrating-from-php.md) |

Community package, not affiliated with Laravel.
