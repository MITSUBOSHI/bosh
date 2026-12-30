# ADR-0003: Use Rust with zsh-style extensions and defensive behavior

Date: 2026-12-30.

Status: accepted; implementation in progress.

## Requirements

The user requires POSIX compatibility, zsh-compatible `[[ ... ]]` and arrays, a security-conscious shell, and implementation in the latest Rust version.

## Decision

Pin Rust 1.101.0. Ordinary scalar expansion follows POSIX; additional conditions and arrays follow zsh defaults rather than compatibility options such as `KSH_ARRAYS`. Arrays are one-based, with comparison tests for negative indices, joining under quoting, and associative arrays.

Rust's memory safety alone does not make a shell secure. Test configuration execution boundaries, secret-bearing diagnostics, output failures, process management, and terminal handling. Do not disable standard mechanisms such as eval in a way that breaks POSIX compatibility.

## Current limitations

Implementation and validation started on Linux. Full POSIX support and the required zsh extensions are incomplete, so the criteria for switching to a default shell are not met. Track verified behavior and remaining work in the [implementation status](../implementation-status.md) and [security policy](../security.md).
