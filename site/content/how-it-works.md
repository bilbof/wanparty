---
title: How WAN Party works
description: What WAN Party does with your packets, who can see what, and what it will not do.
---

# How WAN Party works


> ## Tl;dr
>
> WAN Party lets your friends' computers talk to the games you pick, and blocks everything else. Traffic is encrypted, strangers can't join, and nobody gets onto your home network.
>
> What you're doing is letting friends send packets to a program on your computer, same as at a real LAN party. If you'd be happy to have them on your wifi, you're good.

{{contents}}

## What WAN Party does

Many games can find and join matches on a local network but not over the Internet. WAN Party gives each player's computer an extra network interface. Packets a game sends there are delivered to friends in the same party, wherever they are, so the game needs no changes.

A VPN can do this too, but a VPN often joins whole computers together. WAN Party starts from the other end: nothing is shared until you allow a particular program in a particular party.

{{diagram}}

## Who is who

The first time it runs, WAN Party makes an Ed25519 key pair. The public key is your identity, which you share through invites.

Your address in games is calculated from your public key: the first 32 bits, reduced to fit `198.18.0.0/15`, a range reserved for testing that isn't used on the internet. Everyone therefore works out the same address for you without anyone handing addresses out. Two people could get the same one: for a party of 8, the chance is about 1 in 4,700. If that happens, the person joining gets the next address instead, calculated from the next 32 bits of their key. There are eight to try.

Connections use a hybrid post-quantum key exchange (X25519 + ML-KEM-768), so traffic recorded today should stay private even from future quantum computers. Identities are still Ed25519, which a quantum computer could forge; my expectation is n0 will in future permit post-quantum identity keys in Iroh; interesting post [here](https://iroh.computer/blog/iroh-post-quantum-handshakes).

## Parties and invites

A party is a random 128-bit number plus each member's own list of who's in it. There's no owner and no central copy. Two computers connect only if **each has the other on its list for that party**.

An invite holds the inviter's public key and a random 128-bit secret. It works once, only while the inviter is in the party, and it's cancelled when a newer invite is made. Whoever uses it first gets in, so send it privately.

Joining a party means accepting everyone already in it, as listed by the person who invited you. After that, when a member adds someone, the others are told, but each is asked before connecting to the newcomer. If you remove someone, your computer remembers, so others can't bring them back on your side. They stay connected to anyone who hasn't removed them.

| Message | Sent when |
|---|---|
| `join SECRET NAME` | Using an invite. The reply is the party's number, name and members, and which of the eight addresses each person uses. |
| `hello PARTY ADDRESS` | Connecting to a member, with which of your eight addresses you use (0 to 7). The reply is `welcome` and theirs, or the connection is closed. |
| `member KEY ADDRESS NAME` | Telling other members who else is in the party. |
| `name NAME` | Telling members your name, when you connect and when you change it. |

Alongside the above control protocol, each peer sends an 8-byte heartbeat five times a second, carrying a counter and how much it has seen go missing, to measure loss and freezes.

## Finding each other and connecting

WAN Party uses [iroh](https://www.iroh.computer) 1.7, an open-source library for connecting computers by public key. Connections use QUIC with TLS 1.3, and each side proves it holds its private key (raw public keys, RFC 7250). Reaching the right key means reaching the right computer.

1. Your computer connects to a nearby public relay and publishes which relay it's using, under its public key.
2. A friend looks up your key and first reaches you through the relay.
3. The two computers exchange their network addresses and send to each other at the same time, so each router treats the other side's packets as replies. This is called hole punching.
4. Once a direct route works, traffic moves to it.

iroh may also ask your router to forward a port to WAN Party while it's running, using UPnP, NAT-PMP or PCP where the router supports them. Only WAN Party's encrypted connection listens there.

If two networks never allow a direct route, traffic stays on the relay. It's still encrypted, but slow, and the app says so.

## The virtual network

The interface is a `utun` device on macOS and a `tun` device on Linux. Each IPv4 packet becomes one unreliable QUIC datagram, so a lost packet is simply lost, as on a real network, and doesn't hold up the ones behind it. The largest packet is 1,150 bytes, which fits in one datagram.

LAN games find each other by broadcasting. WAN Party sends a copy of each UDP broadcast to every member. On arrival it's readdressed to the receiving computer and its checksums are corrected.

WAN Party isn't a router. It accepts packets only if the source is the address belonging to the sender's key and the destination is your party address or the broadcast address. Friends can't use your computer to reach your home network or the internet through it. IPv6 and IPX aren't carried.

## The gate

For each packet, WAN Party looks up which program on your computer owns the local port. All of these must be true for it to pass:

- The port is 1024 or above, and isn't 2049, 3283, 5353 or 5900. This rules out file sharing, remote login, screen sharing and similar services even if you approve them.
- A program owns the port, and it runs under your user account. Ports held by the system or another user are always blocked.
- You've allowed that program in this party.

If you haven't decided yet, the packet is dropped and you're asked once. Incoming packets can raise at most three questions per person, so scanning your ports can't bury you in them. WAN Party's own traffic is never carried. Ping requests and replies are allowed; other ICMP messages aren't.

Blocking a program takes effect on the next packet, even in the middle of a game.

## Admin rights

Creating a network interface needs admin rights, and WAN Party uses them only for that. It starts a copy of itself as a helper, through the normal macOS password window or `sudo`. The helper creates the interface, passes it to the main program over a private socket, and quits. The interface disappears when you leave. By default nothing is installed.

On a Mac you can choose to install that helper, so you're asked for your password only once. macOS starts it when you join a party, and it quits after ten quiet seconds. It accepts requests only from the user account that installed it, and a request is just an address, which must be in WAN Party's own range. Any program running as you could ask it for such an interface, but that gives no access to your files or your other networks. You can remove it in Settings.

## Who can learn what

| Who | What they can see |
|---|---|
| People in your party | Your IP address, name, public key, when you're online, who else you listed in the party, and anything an allowed program sends. |
| Someone who has your public key | Whether you're online and, by attempting a connection, possibly your IP address. They're refused before any game traffic passes. Every invite contains your key. |
| The relay and lookup services | Your IP address, public key, whose key you're contacting, and how much relayed data passes. Not its contents. They're run by n0, the makers of iroh. |
| This website, on Cloudflare, and GitHub | Your IP address, when you download WAN Party and when the Mac app checks for a new version once a day. The check sends no name, key or version. Turn it off in Settings, General. |
| Your internet provider | That you're exchanging encrypted traffic with your friends' addresses. |
| Me, the person who makes WAN Party | Nothing about who you play with or what. There are no accounts or analytics. The activity log stays on your computer. |

## Attacks considered

| Attack | What stops it |
|---|---|
| Listening in or changing traffic | TLS 1.3 encryption between the two computers, including through a relay. |
| Posing as a friend | Needs their private key. Game packets with a source address that doesn't match the sender's key are dropped. |
| Guessing or reusing an invite | 128-bit secret, single use. |
| A member adding strangers | Once you're in a party, you're asked before anyone new connects to you. Saying no means your computers never connect in that party. |
| A friend exploring your computer | Only programs you allowed can be reached. System ports are never carried. |
| A friend attacking an allowed game | **Not prevented.** See below. |
| Malware already on your computer | **Not prevented.** It could read your key or change what you've allowed. |

## Known limits

- **Old games have old bugs.** Many were never built to withstand a hostile player, and some have known security holes. An allowed game is exposed to everyone in the party.
- **You allow a program, not a port.** Everything it opens can be reached. Be careful with programs that run others, such as Java, Python or Wine: allowing one covers everything it runs.
- **Programs are recognised by where they are on disk.** If something replaces the file, the new one has the same permission.
- **Port lookups are reused for up to two seconds.** If an allowed program closes a port and another program opens the same one straight away, the second could briefly be reached.
- **Your friends learn your IP address.** That's how a direct connection works.
- **Finding each other depends on n0's free service.** If it's down, new connections can fail. Connections that are already direct don't need it to carry traffic.

## Using it sensibly

- Party with people you know, and send invites in a private chat.
- Allow only the game you're playing. Read the program's path before you say yes.
- Leave when you've finished. Nothing is connected when you're not in a party.
- Keep your games and your system up to date.
- Never share `secret.key`. If someone may have copied it, delete it to get a new identity, and ask friends to remove the old one.
