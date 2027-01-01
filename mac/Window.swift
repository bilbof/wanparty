// The window: live numbers, parties, friends, activity and settings.
import Charts
import SwiftUI

enum Section: String, CaseIterable, Identifiable {
    case overview = "Overview", parties = "Parties", friends = "Friends", activity = "Activity", general = "General", debug = "Debug", about = "About"
    var id: String { rawValue }
    var icon: String { switch self { case .overview: "waveform.path.ecg"; case .parties: "party.popper"; case .friends: "person.2"; case .activity: "list.bullet.rectangle"; case .general: "gearshape"; case .debug: "stethoscope"; case .about: "info.circle" } }
}

struct Main: View {
    @ObservedObject var m: Model
    @State var chosen: String?
    var body: some View {
        HStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 2) {
                ForEach(Section.allCases) { s in
                    Button { m.section = s } label: { Label { Text(s.rawValue) } icon: { Image(systemName: s.icon).frame(width: 18) }.frame(maxWidth: .infinity, minHeight: 28, alignment: .leading).padding(.horizontal, 8).contentShape(Rectangle()) }
                        .buttonStyle(.plain).background(m.section == s ? Color.primary.opacity(0.1) : .clear, in: RoundedRectangle(cornerRadius: 6)).accessibilityAddTraits(m.section == s ? .isSelected : [])
                }
                Spacer()
            }.padding(10).frame(width: 170).background(Color.primary.opacity(0.03))
            Divider()
            ScrollView { VStack(alignment: .leading, spacing: 20) {
                if m.section != .about { Text(m.section.rawValue).font(.title2).bold() }
                ErrorBar(m: m)
                if m.section == .overview || m.section == .parties { InviteOffer(m: m) }
                if m.section == .overview { UpdateNote(m: m) }
                page
            }.padding(24).frame(maxWidth: .infinity, alignment: .leading) }
        }.frame(minWidth: 680, minHeight: 460)
    }
    @ViewBuilder var page: some View { switch m.section { case .overview: overview; case .parties: parties; case .friends: friends; case .activity: activity; case .general: general; case .debug: debug; case .about: about } }

    // ---- overview ----
    @ViewBuilder var overview: some View {
        if let n = m.all.now {
            PartyActions(m: m, now: n)
            facts(n)
            HStack(alignment: .top, spacing: 16) { delay; traffic }
            people(n)
            Card("Play a game") {
                Row("1. Open a LAN game", "Everyone needs the same game and version. Look for Network, LAN or Local in its multiplayer menu.", first: true) {}
                Row("2. Allow it here", "WAN Party asks the first time. The question may be behind your game.") {}
                Row("3. Can't see each other's game?", "If the game's options let you choose a network or IP address, pick \(n.ip).") { Button("Copy") { m.copy(n.ip, "Your address is copied.") } }
            }
        } else {
            VStack(spacing: 14) {
                Logo(size: 84)
                Text(m.entering.map { "Joining \($0)..." } ?? "You're not in a party").font(.title3).bold()
                Text("Nothing is connected. Join one to see who's here and how fast the connection is.").foregroundStyle(.secondary).multilineTextAlignment(.center)
                if m.entering != nil { ProgressView().controlSize(.small) } else { HStack { if let p = m.next { Button("Join \(p.name)") { m.join(p) }.buttonStyle(.borderedProminent) }; Button("New party...") { m.create() }; Button("Use an invite...") { m.useInvite() } } }
            }.frame(maxWidth: .infinity).padding(.top, 50)
        }
    }
    func facts(_ n: Now) -> some View {
        let got = n.members.reduce(0) { $0 + $1.got }, sent = n.members.reduce(0) { $0 + $1.sent }, blocked = n.members.reduce(0) { $0 + $1.blocked }
        return HStack(spacing: 12) { fact(n.name, "for \(time(n.secs))"); fact("\(n.here) of \(n.members.count)", "friends here"); fact(size(got), "received"); fact(size(sent), "sent"); fact("\(blocked)", "packets blocked") }
    }
    var delay: some View {
        Card("Delay") {
            Chart(m.samples.filter { $0.ms != nil }) { s in LineMark(x: .value("Time", s.at), y: .value("ms", s.ms ?? 0)).foregroundStyle(by: .value("Friend", s.name)) }
                .chartYAxisLabel("ms").chartXAxis(.hidden).chartYScale(domain: .automatic(includesZero: true)).frame(height: 130).padding(12)
        }
    }
    var traffic: some View {
        Card("Traffic") {
            Chart(totals) { t in LineMark(x: .value("Time", t.at), y: .value("KB/s", t.kb)).foregroundStyle(by: .value("Direction", t.way)) }
                .chartForegroundStyleScale(["Received": Color.blue, "Sent": Color.orange]).chartYAxisLabel("KB/s").chartXAxis(.hidden).frame(height: 130).padding(12)
        }
    }
    func people(_ n: Now) -> some View {
        Card("People") {
            if n.members.isEmpty { Empty("Nobody else yet.") }
            ForEach(Array(n.members.enumerated()), id: \.element.id) { i, p in Row(p.name, detail(p), first: i == 0) { Text(p.route).monospacedDigit().foregroundStyle(.secondary); Dot(m: p) } }
        }
    }
    func detail(_ p: Member) -> String {
        if !p.here { return p.ip }
        let lost = String(format: "%.1f", p.lost ?? 0)
        if p.stuck { return "Nothing has arrived for \(Int(p.silent ?? 0)) seconds. Looking for another route." }
        let froze = (p.freezes ?? 0) == 0 ? "" : ", froze \(p.freezes!) \(p.freezes! == 1 ? "time" : "times") (longest \(String(format: "%.1f", p.longest ?? 0)) s)"
        return (p.direct ? "Direct" : "Through a relay, so slower") + ". \(lost)% lost\(froze), \(size(p.got)) received, \(size(p.sent)) sent"
    }
    struct Total: Identifiable { var id: String; var at: Date; var kb: Double; var way: String }
    var totals: [Total] {
        var out: [Total] = []
        for (t, s) in Dictionary(grouping: m.samples, by: \.at).sorted(by: { $0.key < $1.key }) {
            let got = s.reduce(0.0) { $0 + $1.got } / 1000, sent = s.reduce(0.0) { $0 + $1.sent } / 1000
            out.append(Total(id: "r\(t.timeIntervalSince1970)", at: t, kb: got, way: "Received")); out.append(Total(id: "s\(t.timeIntervalSince1970)", at: t, kb: sent, way: "Sent"))
        }
        return out
    }
    func fact(_ a: String, _ b: String) -> some View { VStack(alignment: .leading, spacing: 2) { Text(a).font(.title3).bold().monospacedDigit().lineLimit(1).minimumScaleFactor(0.7); Text(b).font(.caption).foregroundStyle(.secondary) }.frame(maxWidth: .infinity, alignment: .leading) }
    func time(_ s: Int) -> String { s < 60 ? "\(s) s" : s < 3600 ? "\(s / 60) min" : "\(s / 3600) h \(s % 3600 / 60) min" }

    // ---- parties ----
    @ViewBuilder var parties: some View {
        HStack { Button("New party...") { m.create() }; Button("Use an invite...") { m.useInvite() } }.disabled(m.all.now != nil || m.entering != nil).help(m.all.now != nil ? "Leave the party you're in first" : "")
        if m.all.parties.isEmpty { Card { Empty("No parties yet.") } } else {
            Picker("Party", selection: Binding(get: { party?.name ?? "" }, set: { chosen = $0 })) { ForEach(m.all.parties) { Text($0.name).tag($0.name) } }.fixedSize()
        }
        if let p = party {
            let live = m.all.now?.name == p.name
            if live, let n = m.all.now { PartyActions(m: m, now: n) }
            HStack {
                if live { Label("You're in it now", systemImage: "circle.fill").foregroundStyle(.green).font(.callout) } else { Button("Join") { m.join(p) }.disabled(m.all.now != nil || m.entering != nil) }
                Spacer()
                Button("Rename...") { if let n = m.prompt("Rename \(p.name)", "Only you see this name.", p.name, "Rename") { chosen = n.lowercased(); m.act(["party", "rename", "--", p.name, n]) } }.disabled(live)
                Button("Delete...") { m.confirm("Delete \(p.name)?", "Its members and app choices are removed from this Mac. You'd need a new invite to go back.", "Delete", ["party", "delete", p.name]) }.disabled(live)
            }
            Card("Members") {
                if p.members.isEmpty { Empty("Just you.") }
                ForEach(Array(p.members.enumerated()), id: \.element.id) { i, f in Row(f.name, "Key \(f.key)", first: i == 0) { Button("Remove...") { m.confirm("Remove \(f.name) from \(p.name)?", "You won't connect to each other there. Others in the party still can.", "Remove", ["friend", "remove", f.name, "--party", p.name]) } } }
            }
            Card("Apps") {
                if p.apps.isEmpty { Empty("None yet. Open a LAN game while you're in the party and you'll be asked.") }
                ForEach(Array(p.apps.enumerated()), id: \.element.id) { i, a in Row(a.name, a.path, first: i == 0) { Button("Ask again") { m.act(["app", "--party", p.name, "reset", a.path]) }.help("Take back your answer"); AppSwitch(m: m, app: a, party: p.name) } }
            }
            Text("Everyone in \(p.name) can reach an allowed app, on any port it opens. Nothing else on this Mac can be reached.").font(.caption).foregroundStyle(.secondary)
        }
    }
    var party: Party? { m.all.parties.first { $0.name == chosen } ?? m.all.parties.first { $0.name == m.all.now?.name } ?? m.all.parties.first }

    // ---- friends, activity ----
    @ViewBuilder var friends: some View {
        Card {
            let friends = m.all.friends.filter { f in m.all.parties.contains { $0.members.contains { $0.key == f.key } } }
            if friends.isEmpty { Empty("People appear here once you've been in a party together.") }
            ForEach(Array(friends.enumerated()), id: \.element.id) { i, f in
                let ps = m.all.parties.filter { $0.members.contains { $0.key == f.key } }.map(\.name)
                Row(f.name, (f.called.map { "Calls themselves \($0). " } ?? "") + "In \(ps.joined(separator: ", ")). Key \(f.key)", first: i == 0) {
                    Button("Nickname...") { if let n = m.prompt("Nickname for \(f.called ?? f.name)", "Only you see this. Leave it empty to use the name they chose.", f.called == nil ? "" : f.name, "Save", empty: true) { m.act(["friend", "rename", "--", f.name, n]) } }
                    Button("Remove...") { m.confirm("Remove \(f.name)?", "They're taken out of all your parties, on your side.", "Remove", ["friend", "remove", f.name]) }
                }
            }
        }
        Text("People choose their own names, and you see it when they change theirs. A key identifies someone's computer, so nobody can pose as them. To be sure who you're talking to, compare it with the public key on their About page.").font(.caption).foregroundStyle(.secondary)
    }
    @ViewBuilder var activity: some View {
        HStack { Text("Kept on this Mac only.").foregroundStyle(.secondary); Spacer(); Button("Clear...") { m.confirm("Clear the activity log?", "This can't be undone.", "Clear", ["log", "--clear"]) }.disabled(m.events.isEmpty) }
        Card {
            if m.events.isEmpty { Empty("Nothing has happened yet.") }
            LazyVStack(spacing: 0) { ForEach(Array(m.events.enumerated()), id: \.offset) { i, e in
                Row(e.text, first: i == 0) { VStack(alignment: .trailing, spacing: 2) { Text(Date(timeIntervalSince1970: Double(e.at)), format: .dateTime.day().month().hour().minute().second()); if !e.party.isEmpty { Text(e.party) } }.font(.caption).foregroundStyle(.secondary) }
            } }
        }.task { await m.loadEvents() }
    }

    // ---- general, about ----
    @ViewBuilder var general: some View {
        Card {
            Row("Your name", "Username that others see", first: true) { Text(m.all.me).foregroundStyle(.secondary); Button("Change...") { if let n = m.prompt("Your name", "Friends see the change the next time you're connected, or right away if you are now.", m.all.me, "Save") { m.act(["name", "--", n]) } } }
            Row("Always show in Dock", "When off, WAN Party is in the Dock only while this window is open") { Toggle("Always show in Dock", isOn: $m.showInDock).toggleStyle(.switch).labelsHidden() }
            Row("Open at login", "Opens the app. This won't auto-join a party") { Toggle("Open at login", isOn: Binding(get: { m.atLogin }, set: { m.atLogin = $0 })).toggleStyle(.switch).labelsHidden() }
        }
        Card("Updates") {
            Row("Check for updates", m.updateSaid ?? m.update.map { "Version \($0) is available" } ?? "Once a day. Asks wanparty.bilbof.com for the newest version number, and sends nothing about you", first: true) {
                if m.update != nil { Button("Download...") { m.getUpdate() } } else { Button("Check now") { Task { await m.lookForUpdate(asked: true) } }.disabled(m.updateSaid == "Checking...") }
                Toggle("Check for updates", isOn: $m.checkUpdates).toggleStyle(.switch).labelsHidden()
            }
        }
        Card("Password") {
            Row("Join without my password", "Installs a small helper, so macOS asks only this once. The helper can only add WAN Party's network, only for your user account, and runs only for a moment when you join. Turning this off removes it.", first: true) {
                Toggle("Join without my password", isOn: Binding(get: { m.helperInstalled }, set: { m.setHelper($0) })).toggleStyle(.switch).labelsHidden()
            }
        }
        Card("Your data") {
            Row("Files", m.all.dir, first: true) { Button("Show in Finder") { NSWorkspace.shared.open(URL(fileURLWithPath: m.all.dir)) } }
            Row("Terminal", "Copies a command that lets you type `wanparty` in Terminal") { Button("Copy command") { m.copy("sudo mkdir -p /usr/local/bin && sudo ln -sf '\(m.tool.path)' /usr/local/bin/wanparty", "Copied.") } }
        }
        Card("Uninstall") {
            Row("Uninstall WAN Party", "Removes the app and all related config, including your private key.", first: true) { Button("Uninstall...", role: .destructive) { m.uninstall() }.disabled(m.removing) }
        }
        if let c = m.copied { Text(c).font(.callout).foregroundStyle(.secondary) }
    }
    @ViewBuilder var debug: some View {
        Text("If something isn't working, run the checks, then copy the report and send it to whoever is helping you.").foregroundStyle(.secondary)
        HStack { Button("Run checks") { m.check() }.disabled(m.checking); Button("Copy report") { m.copy(m.report, "Report copied.") }; if m.checking { ProgressView().controlSize(.small) }; if let c = m.copied { Text(c).font(.callout).foregroundStyle(.secondary) } }
        Card("Connections") {
            if let n = m.all.now, !n.members.isEmpty { ForEach(Array(n.members.enumerated()), id: \.element.id) { i, p in Row(p.name, detail(p), first: i == 0) { Text(p.route).monospacedDigit().foregroundStyle(.secondary); Dot(m: p) } } }
            if m.network.isEmpty { Empty("Freezes and route changes will be listed here.") }
            ForEach(Array(m.network.prefix(40).enumerated()), id: \.offset) { _, e in
                HStack(alignment: .top, spacing: 12) { Text(Date(timeIntervalSince1970: Double(e.at)), format: .dateTime.hour().minute().second()).foregroundStyle(.secondary).monospacedDigit(); Text(e.text).fontWeight(e.text.contains("nothing arrived") ? .bold : .regular).textSelection(.enabled); Spacer(minLength: 0) }.font(.caption).padding(.horizontal, 12).padding(.vertical, 3)
            }
        }
        if let c = m.checks { Card("Checks") { 
            // Each result is a word, a name in a fixed-width column, and an explanation.
            let rows = c.split(separator: "\n").map(String.init).filter { $0.hasPrefix("ok ") || $0.hasPrefix("CHECK ") }
            if rows.isEmpty { Empty(c) }
            ForEach(Array(rows.enumerated()), id: \.offset) { i, l in
                let good = l.hasPrefix("ok"), rest = l.dropFirst(6), detail = String(rest.dropFirst(22))
                Row(rest.prefix(22).trimmingCharacters(in: .whitespaces), detail.prefix(1).uppercased() + detail.dropFirst(), first: i == 0) { Image(systemName: good ? "checkmark.circle" : "exclamationmark.triangle.fill").foregroundStyle(good ? Color.secondary : .orange).accessibilityLabel(good ? "Fine" : "Needs a look") }
            }
 } }
        Card("What WAN Party has been doing") {
            if m.ran.isEmpty { Empty("No activity yet.") }
            LazyVStack(spacing: 0) { ForEach(Array(m.ran.reversed().enumerated()), id: \.element.id) { i, r in
                Row(r.what, r.said.isEmpty ? nil : r.said, first: i == 0) { Text(r.at, format: .dateTime.hour().minute().second()).font(.caption).foregroundStyle(.secondary); Image(systemName: r.ok ? "checkmark.circle" : "xmark.octagon.fill").foregroundStyle(r.ok ? Color.secondary : .red).accessibilityLabel(r.ok ? "Worked" : "Failed") }
            } }
        }
    }
    @ViewBuilder var about: some View {
        HStack(spacing: 18) { Logo(size: 84); VStack(alignment: .leading, spacing: 4) { Text("WAN Party").font(.title).bold(); Text("Version \(m.all.version)").foregroundStyle(.secondary); Text("LAN games with friends, over the internet.") } }
        Card("Your public key") { Row("Safe to share", "\(m.all.key)\n\nFriends' computers recognise yours by it. It can't be used to pose as you or join your parties, but whoever has it can tell when you're in a party and may learn your IP address.", first: true) { Button("Copy") { m.copy(m.all.key, "Copied.") } } }
        Card("What it does") {
            Row("Straight between friends", "Traffic is encrypted end to end. Public servers enable user discovery and relay traffic if a direct route is impossible (rare).", first: true) {}
            Row("Closed by default", "Only apps (processes + ports) you allow can be reached by people in the party, and only while the party is active.") {}
            Row("Your password", "macOS asks for it because adding a network interface needs admin rights. This is used only for creating the interface, your password is not stored. You can choose to be asked only once in General settings.") {}
            Row("No account, no analytics", "WAN Party has no server of its own. Relays and lookup are run by n0, the makers of iroh.") {}
        }
    }
}
