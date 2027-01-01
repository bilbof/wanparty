---
title: "WAN Party: LAN parties over the internet"
description: Play LAN games with friends anywhere. Computers connect directly, and only the games you allow get through.
---

# Long distance LAN parties

WAN Party connects computers peer to peer, which enables you to play games with a LAN mode over the Internet.

{{downloads}}

Free. No signup or account required.

{{scene}}

Above is a small demo showing two copies of a game (peers) connected by WAN Party. **Click either screen to play**, with the arrow keys or WASD, and space. You can change game or click the WAN Party icon to allow/block traffic.

## Long distance partying

{{connect}}

### Swap a code

Create a party and send your friend an invite code.

### Connect via public relay

A public relay is used for the initial connection. Data is encrypted end to end between peers.

### Connect P2P

A peer-to-peer connection is established, using NAT hole punching.

### Play

Traffic now goes straight between peers. Open a game and start a LAN party.

## Apps blocked by default

Games (and other applications) cannot use a WAN Party connection without your permission.

{{gate}}

## Ergonomic on macOS and Linux

Try the Mac app below. There's no Windows version yet.

{{app}}

## Fine grained control

WAN Parties are peer to peer, and don't have a concept of a host.

Permissions are set by peers. This means you alone have control over which apps are permitted.

Try a live demo of the CLI (optional on Mac) here.

{{terminal}}

## FAQ

### Will it work with my game?

It should if the game has a LAN mode over TCP or UDP on IPv4. Ancient games that use IPX won't work.

### Do my games need changing?

No, but some games require you to specify the LAN IP to use (choose the one starting with `198.18` or `198.19`).

### How fast is it?

As fast as the internet between you. Connections are mostly direct. If a direct route is impossible then traffic is relayed which will generally be slower.

### Why does it ask for my password?

Adding a network interface needs admin rights. A small helper does that and then exits. WAN Party itself never runs as admin. On a Mac you can install the helper, so you're asked only once.

### Why does macOS warn me about it?

It isn't signed with a paid Apple developer account, so macOS can't say who made it. The first time, open it, then go to System Settings, Privacy & Security and click Open Anyway.

### How do I install it?

See the [download instructions](/download).

### Do I need an account?

No. There's no sign-up, and no WAN Party server. You and your friends just need a copy of the WAN Party client application.

### Does it respect privacy?

Yes. I don't collect anything. Relays will see your IP address but can't read traffic. The code is [public](https://github.com/bilbof/wanparty), please verify for yourself.

### Is it safe?

Yes, WAN Party is reasonably safe. Play with people you trust, and read [how it works](/how-it-works) to understand the limits.

## Get your friends together

{{downloads}}
