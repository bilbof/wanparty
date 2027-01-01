// What drops down from the menu bar.
import SwiftUI

struct Panel: View {
    @ObservedObject var m: Model
    var open: (Section?) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            header.padding(.horizontal, 8).padding(.vertical, 4)
            ErrorBar(m: m)
            InviteOffer(m: m)
            UpdateNote(m: m)
            Divider()
            if let now = m.all.now { inside(now) } else { outside }
            Divider()
            MenuRow { open(nil) } content: { Text("Settings..."); Spacer(); Text("⌘,").foregroundStyle(.tertiary) }.keyboardShortcut(",")
            MenuRow { NSApp.terminate(nil) } content: { Text("Quit WAN Party"); Spacer(); Text("⌘Q").foregroundStyle(.tertiary) }.keyboardShortcut("q")
        }.padding(8).frame(width: 300)
    }

    var header: some View {
        HStack(spacing: 10) {
            Logo(size: 32)
            VStack(alignment: .leading, spacing: 1) {
                Text(m.all.now?.name ?? "WAN Party").font(.headline)
                Text(m.entering.map { "Joining \($0)..." } ?? m.all.now.map { $0.here == 0 ? "Connected, nobody else here" : "Connected with \($0.here) of \($0.members.count)" } ?? "Not connected").font(.caption).foregroundStyle(.secondary)
            }
            Spacer()
            if m.entering != nil { ProgressView().controlSize(.small) } else if m.all.now != nil { Button("Leave") { m.act(["leave"]) } }
        }
    }

    @ViewBuilder var outside: some View {
        if m.all.parties.isEmpty { Text("Make a party, or use an invite a friend sent you.").font(.callout).foregroundStyle(.secondary).padding(8) } else {
            label("Your parties")
            ForEach(m.all.parties) { p in
                HStack(spacing: 8) {
                    VStack(alignment: .leading, spacing: 1) { Text(p.name); Text(p.people).font(.caption).foregroundStyle(.secondary).lineLimit(1) }
                    Spacer()
                    Button("Join") { m.join(p) }.controlSize(.small).accessibilityLabel("Join \(p.name)")
                }.padding(.horizontal, 8).padding(.vertical, 3)
            }.disabled(m.entering != nil)
            Divider()
        }
        MenuRow { m.create() } content: { Image(systemName: "plus").frame(width: 16); Text("New party...") }
        MenuRow { m.useInvite() } content: { Image(systemName: "ticket").frame(width: 16); Text("Use an invite...") }
    }

    @ViewBuilder func inside(_ now: Now) -> some View {
        ForEach(now.questions) { q in
            VStack(alignment: .leading, spacing: 5) {
                Text(q.title).bold()
                ForEach(q.facts, id: \.self) { Text($0).font(.caption) }
                Text(q.means).font(.caption).foregroundStyle(.secondary)
                HStack { Button("Don't \(q.yes)") { m.answer(q, false) }; Button(q.yes) { m.answer(q, true) } }.controlSize(.small)
            }.fixedSize(horizontal: false, vertical: true).padding(10).frame(maxWidth: .infinity, alignment: .leading).background(Color.sun.opacity(0.2), in: RoundedRectangle(cornerRadius: 8))
        }
        MenuRow { m.copy(now.ip, "Your address is copied.") } content: { Image(systemName: "laptopcomputer").frame(width: 16); Text("\(now.me) (you)"); Spacer(); Text(now.ip).foregroundStyle(.secondary).monospacedDigit() }.help("Copy your address, for games that ask for one")
        if !now.members.isEmpty { label("People") }
        ForEach(now.members) { p in
            MenuRow { m.copy(p.ip, "\(p.name)'s address is copied.") } content: { Dot(m: p).frame(width: 16); Text(p.name); Spacer(); Text(p.here && !p.direct ? "relayed, \(p.route)" : p.route).foregroundStyle(.secondary).monospacedDigit() }
                .help("Copy \(p.ip)").contextMenu { Button("Remove from \(now.name)...") { m.confirm("Remove \(p.name) from \(now.name)?", "You won't connect to each other there. Others in the party still can.", "Remove", ["friend", "remove", p.name, "--party", now.name]) } }
        }
        if now.members.isEmpty {
            Button { m.invite() } label: { Label(m.copied ?? "Copy an invite to send", systemImage: m.copied == nil ? "person.badge.plus" : "checkmark").frame(maxWidth: .infinity) }.buttonStyle(.borderedProminent).controlSize(.large).padding(.horizontal, 8).padding(.vertical, 4)
        } else { MenuRow { m.invite() } content: { Image(systemName: m.copied == nil ? "person.badge.plus" : "checkmark").frame(width: 16); Text(m.copied ?? "Copy an invite") } }
        Divider()
        label("Apps")
        if now.apps.isEmpty { Text("Open a LAN game and you'll be asked about it.").font(.callout).foregroundStyle(.secondary).padding(.horizontal, 8).padding(.bottom, 4) }
        ForEach(now.apps) { a in
            HStack(spacing: 8) { Text(a.name); Spacer(); Text(a.ports.joined(separator: ", ")).font(.caption).foregroundStyle(.secondary).lineLimit(1); AppSwitch(m: m, app: a, party: now.name) }.padding(.horizontal, 8).frame(minHeight: 26).help(a.path)
        }
    }
    func label(_ s: String) -> some View { Text(s).font(.caption).fontWeight(.semibold).foregroundStyle(.secondary).padding(.horizontal, 8).padding(.top, 2) }
}
