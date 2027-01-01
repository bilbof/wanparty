# WAN Party

Play LAN games with friends over the internet. [wanparty.bilbof.com](https://wanparty.bilbof.com).

This app enables peer to peer connectivity over WAN in pre-existing applications.
For instance, WAN Party lets you use games in LAN mode (avoiding direct IP, ie opening ports / disabling firewalls etc.) with peers over the Internet.

There's a macOS app and a CLI, tested and working on Mac and Linux.

In general I expect this to work with many LAN party games but YMMV and bug fixes are welcome!

> **Note**: on macOS, because the app is not signed, after you open it you'll need to go to System Settings > Privacy & Security and click "Open Anyway" to permit using the app.

## How it works

In the app/cli you create a party.
You can invite others to the party (they will need WAN Party installed too).
If they accept the invite, they are added to the party.
This allows you to send packets (which are encrypted) between peers.
Packets are also filtered on both the sender and receiver side by WAN Party.
Every app that wishes to send packets must be approved (WAN Party defaults to blocking everything).
Approving apps should be fairly intuitive, for instance when a packet is received by WAN Party on your machine, rather than just block it by default (which it does), it will look at the process listening on the sending port and then prompt you for something like "would you like app X to send packets to peers on party Y?". If you say yeah sure, Counter Strike can indeed send packets to my friend, then the next packet that is sent is allowed. Your friend on the other side must also do the same when they receive packets (again they will be prompted). Conversely, disabling an app or leaving a party blocks the packets to+from the app or all packets respectively, instantly.

Under the hood WAN Party adds a network virtual interface. You'll see a password prompt for this bit.
Packets sent over the interface are delivered to the WAN Party program, which then sends the packets (encrypted) to peers in the party.
One gotcha: in some games / programs that you might want to use WAN Party for, you may need to set the IP address to this new virtual interface address (in the range 198.18.0.0/15, so starting with 198.18 or 198.19). For example, in Command and Conquer Generals: Zero Hour, you need to go to Options > Network > LAN IP and select the vif.
If you're freaked out by this, it's very easy to remove WAN Party. Just use the uninstall feature in settings (or `wanparty uninstall` on Linux) which cleans up config files and then deletes the app.

User discovery (you are just sharing a public key with peers) is done via relays provided by the iroh maintainers n0. Essentially both peers publish their home/nearest relay they are using with their public key to n0's lookup service. Then when a peer receives an invite (which includes the public key), they go look up the relay using the public key and establish the initial connection through the relay. Then the peers exchange network addresses and establish a direct connection using NAT hole punching, only falling back to relay servers if there is some issue.

FYI WAN Party doesn't provide anonymity. Iroh [relay servers](https://docs.iroh.computer/concepts/relays) run by the Iroh maintainers n0 will see your IP address and who is interacting with who, but don't see any contents, and 9 times out of 10 (apparently) a direct connection is possible so their servers are mostly used just for establishing the direct connection.

Read more about how it works [here](https://wanparty.bilbof.com/how-it-works).

## Why?

So you could use Wireguard or Tailscale instead.
There is a micro bit of faff with Wireguard, eg doing key exchanges, and Tailscale requires an account, but absolutely it does work. My main issue with most VPNs is they aren't super surgical in what they permit. 
By default, Tailscale lets machines on your tailnet reach every port on your computer (subject to your firewall). If you set up a subnet router, they can reach your LAN too. There are various features of Tailscale that make this safer, but they are opt-in.

You could instead use public servers for games that have match-making built in.
Unfortunately this means you have to involve and somewhat trust a random third party server.

The reason I like WAN Party, and obviously I am biased, is that it is extremely stingy with what it grants peers. It does packet filtering on both sending and receiving packets, and if they don't match rules that you yourself have set, then the packets are blocked. For instance ports below 1024, NFS, screen sharing and network discovery etc are never allowed.
There's zero access to your LAN or ability to route traffic elsewhere. It's also (I would argue) less friction than Wireguard, and doesn't require an account like Tailscale.

## Parties

Parties don't have hosts or shared ACLs.
Any member can add another member, but existing members can choose whether they want to accept packets from the new member. ACLs are all defined locally, per user (you control which apps send/receive packets to/from your peers, and who you connect to). There are a few UX features to make this easy to manage.

Multiple parties are supported, but only one can be active at a time.
There are various features for removing/adding friends/parties/members of parties, etc. it should be fairly ergonomic.

## Limits

Look, I wouldn't recommend using this with strangers.
It won't open your LAN up to the Internet / your friends.
But this will enable you to let a third party send packets to a process on your PC.
In principle it's safer than an OG LAN party (your process would not be wide open to the whole LAN for instance). And I'd argue WAN party is also safer than doing direct IP, popping open ports and disabling firewalls.

As a rule of thumb: If you would trust the peers to be on your LAN at all (ie join your home wifi network), then it should be totally fine to use WAN Party with them.

## CLI

```
wanparty party create myparty  make a party (then send a CODE to a friend)
wanparty join CODE             join a party using a CODE
wanparty status                members, connection quality, acls etc
wanparty leave                 leave
wanparty join myparty          rejoin
```

More commands

| | |
|---|---|
| `wanparty party` | list parties. Also `create`, `invite`, `delete` |
| `wanparty friend` | list people. Also `rename`, `remove` |
| `wanparty app` | list apps and the ports they use. Also `allow`, `block`, `reset` |
| `wanparty log` | what happened, and when |
| `wanparty log --network` | freezes and route changes, for finding out why a game stuttered |
| `wanparty check` | find out why something isn't connecting |
| `wanparty update` | see if there's a newer version |
| `wanparty uninstall` | remove WAN Party and everything it keeps (Linux) |

## Development

Needs Rust 1.101 or newer. `cargo build --release` makes the `wanparty` command. On a Mac, `mac/build.sh` makes the app and
its disk image (it also needs Xcode 26 and [uv](https://docs.astral.sh/uv/)), and `mac/build.sh --install` installs it too.

GitHub Actions tests every push. To release, set the version in `Cargo.toml`, run `cargo check` so `Cargo.lock` follows,
commit, then push a matching tag such as `v0.3.0`. It builds everything and publishes the release. The website's
download links and the app's update check follow the newest release by themselves, so don't mark one as a pre-release.

`site/` is the website.

`paintparty` is a small co-operative game for trying it out. It is an ordinary LAN game that knows nothing about WAN Party.
