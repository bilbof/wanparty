---
title: Download WAN Party
description: WAN Party for Macs with Apple silicon, and for Linux on Intel, AMD and ARM.
---

# Download WAN Party

The client application is required for all party members. Everyone should use the same version, as older ones may not connect.

{{downloads}}

## On a Mac

{{note mac}}

## On Linux

{{note linux}}

## Check your download

Each [release on GitHub](https://github.com/bilbof/wanparty/releases/latest) has a `SHA256SUMS` file. Put it next to your download and run:

```
shasum -a 256 --check --ignore-missing SHA256SUMS
```

This shows whether the download was damaged. It can't prove who made it.

## Something else?

There's no Windows version yet, and Macs with an Intel chip aren't supported. It's written in Rust and the code is public, so you can [build it yourself](https://github.com/bilbof/wanparty#development) on other kinds of Linux.
