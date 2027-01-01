// The logo (an Ethernet port) and the few building blocks both windows share.
import SwiftUI

extension Color {
    init(hex: UInt32) { self.init(.sRGB, red: Double(hex >> 16 & 255) / 255, green: Double(hex >> 8 & 255) / 255, blue: Double(hex & 255) / 255) }
    static let sun = Color(hex: 0xFFC82C), ink = Color(hex: 0x1B1725)
}
let lights: [UInt32] = [0xFF4D6D, 0xFF8A3D, 0xFFD23F, 0x4ADE80, 0x2DD4BF, 0x38BDF8, 0x818CF8, 0xF472B6]

/// The opening of an Ethernet port, seen from the front.
struct Port: Shape {
    func path(in r: CGRect) -> Path {
        let pts: [(CGFloat, CGFloat)] = [(0.06, 0.1), (0.94, 0.1), (0.94, 0.68), (0.76, 0.68), (0.76, 0.8), (0.62, 0.8), (0.62, 0.92), (0.38, 0.92), (0.38, 0.8), (0.24, 0.8), (0.24, 0.68), (0.06, 0.68)]
        let p = pts.map { CGPoint(x: r.minX + $0.0 * r.width, y: r.minY + $0.1 * r.height) }
        return Path { q in
            q.move(to: CGPoint(x: (p[0].x + p[1].x) / 2, y: p[0].y))
            for i in 1...p.count { let a = p[i % p.count], b = p[(i + 1) % p.count]; q.addArc(tangent1End: a, tangent2End: b, radius: r.width * (i % p.count < 2 || i == 2 || i == 11 ? 0.07 : 0.028)) }
            q.closeSubpath()
        }
    }
}
struct Pins: Shape {
    var n = 8, top: CGFloat = 0.1, bottom: CGFloat = 0.36, thick: CGFloat = 0.05, only: Int?
    func path(in r: CGRect) -> Path { Path { q in
        for i in 0..<n where only == nil || only == i {
            let x = 0.17 + 0.66 * CGFloat(i) / CGFloat(n - 1)
            q.addRoundedRect(in: CGRect(x: r.minX + (x - thick / 2) * r.width, y: r.minY + top * r.height, width: thick * r.width, height: (bottom - top) * r.height), cornerSize: CGSize(width: thick * r.width * 0.3, height: thick * r.width * 0.3))
        }
    } }
}

struct Logo: View {
    var size: CGFloat
    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: size * 0.225, style: .continuous).fill(LinearGradient(colors: [Color(hex: 0xFFDB57), Color(hex: 0xFFB40F)], startPoint: .top, endPoint: .bottom))
            RoundedRectangle(cornerRadius: size * 0.225, style: .continuous).strokeBorder(LinearGradient(colors: [.white.opacity(0.7), .clear], startPoint: .top, endPoint: .center), lineWidth: size * 0.012)
            ZStack {
                Port().fill(Color(hex: 0xD98C00).opacity(0.55)).offset(y: size * 0.022)
                Port().fill(LinearGradient(colors: [Color(hex: 0x0F0C17), Color(hex: 0x322B45)], startPoint: .top, endPoint: .bottom))
                ForEach(0..<8, id: \.self) { i in Pins(bottom: 0.4, thick: 0.056, only: i).fill(Color(hex: lights[i])) }
            }.frame(width: size * 0.66, height: size * 0.66).offset(y: size * 0.012)
        }.frame(width: size, height: size).accessibilityHidden(true)
    }
}

/// For the menu bar: an outline when you're out, solid when you're in, with a dot when there's a question.
@MainActor func menuIcon(on: Bool, question: Bool) -> NSImage {
    let v = ZStack(alignment: .topTrailing) {
        ZStack {
            if on { Port().fill(.black); Pins(n: 4, top: 0.2, bottom: 0.46, thick: 0.085).fill(.black).blendMode(.destinationOut) }
            else { Port().stroke(.black, lineWidth: 1.4); Pins(n: 4, top: 0.1, bottom: 0.38, thick: 0.075).fill(.black) }
        }.frame(width: 17, height: 17).compositingGroup()
        if question { Circle().fill(.black).frame(width: 6, height: 6).offset(x: 3, y: -1) }
    }.frame(width: 22, height: 18)
    let r = ImageRenderer(content: v); r.scale = 2
    let i = r.nsImage ?? NSImage(); i.isTemplate = true; i.accessibilityDescription = "WAN Party"
    return i
}

struct Dot: View { var m: Member; var body: some View { Circle().fill(!m.here ? Color.secondary.opacity(0.35) : m.direct && !m.stuck ? .green : .orange).frame(width: 8, height: 8).accessibilityHidden(true) } }

/// A row that lights up under the pointer, like a menu item.
struct MenuRow<Content: View>: View {
    var action: () -> Void
    @ViewBuilder var content: Content
    @State private var over = false
    var body: some View {
        Button(action: action) { HStack(spacing: 8) { content }.frame(maxWidth: .infinity, minHeight: 26, alignment: .leading).padding(.horizontal, 8).contentShape(Rectangle()) }
            .buttonStyle(.plain).background(over ? Color.primary.opacity(0.09) : .clear, in: RoundedRectangle(cornerRadius: 6)).onHover { over = $0 }
    }
}

struct Card<Content: View>: View {
    var title: String?
    @ViewBuilder var content: Content
    init(_ title: String? = nil, @ViewBuilder content: () -> Content) { self.title = title; self.content = content() }
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let title { Text(title).font(.headline) }
            VStack(alignment: .leading, spacing: 0) { content }.frame(maxWidth: .infinity, alignment: .leading)
                .background(Color.primary.opacity(0.045), in: RoundedRectangle(cornerRadius: 10))
        }
    }
}
struct Row<Trailing: View>: View {
    var title: String, detail: String?, first = false
    @ViewBuilder var trailing: Trailing
    init(_ title: String, _ detail: String? = nil, first: Bool = false, @ViewBuilder trailing: () -> Trailing) { self.title = title; self.detail = detail; self.first = first; self.trailing = trailing() }
    var body: some View {
        VStack(spacing: 0) {
            if !first { Divider().padding(.leading, 12) }
            HStack(spacing: 10) {
                VStack(alignment: .leading, spacing: 2) { Text(title); if let detail { Text(detail).font(.caption).foregroundStyle(.secondary).textSelection(.enabled).fixedSize(horizontal: false, vertical: true) } }
                Spacer(minLength: 8)
                trailing
            }.padding(.horizontal, 12).padding(.vertical, 9)
        }
    }
}
struct Empty: View { var text: String; init(_ t: String) { text = t }; var body: some View { Text(text).foregroundStyle(.secondary).padding(12) } }

struct ErrorBar: View {
    @ObservedObject var m: Model
    var body: some View { if let e = m.error {
        HStack(alignment: .top, spacing: 8) { Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(.orange); VStack(alignment: .leading, spacing: 3) { Text(e).font(.callout).fixedSize(horizontal: false, vertical: true); if m.section != .debug || !m.windowOpen { Button("Details") { m.openWindow(.debug) }.buttonStyle(.link).font(.callout) } }; Spacer(minLength: 0); Button { m.error = nil } label: { Image(systemName: "xmark") }.buttonStyle(.plain).accessibilityLabel("Dismiss") }
            .padding(10).background(.orange.opacity(0.14), in: RoundedRectangle(cornerRadius: 8)) } }
}
struct AppSwitch: View {
    @ObservedObject var m: Model; var app: AppRule, party: String
    var body: some View { Toggle("Allow \(app.name)", isOn: Binding(get: { app.allowed }, set: { m.act(["app", "--party", party, $0 ? "allow" : "block", app.path]) })).toggleStyle(.switch).controlSize(.mini).labelsHidden() }
}
func size(_ b: Int) -> String { ByteCountFormatter.string(fromByteCount: Int64(b), countStyle: .file) }

/// Invite and leave, the same everywhere. While you're alone, inviting is the thing to do.
struct PartyActions: View {
    @ObservedObject var m: Model; var now: Now
    var body: some View {
        if now.members.isEmpty {
            HStack(spacing: 14) {
                Image(systemName: "person.badge.plus").font(.system(size: 26)).accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 3) { Text("Your party is ready. Invite a friend!").font(.headline); Text("Send them the message, and stay in the party until they've joined.").font(.callout).fixedSize(horizontal: false, vertical: true) }
                Spacer(minLength: 8)
                invite.buttonStyle(.borderedProminent).controlSize(.large)
            }.padding(14).background(Color.sun.opacity(0.28), in: RoundedRectangle(cornerRadius: 10))
            HStack { Spacer(); leave }
        } else { HStack { invite; Spacer(); leave } }
    }
    var invite: some View { Button { m.invite() } label: { Label(m.copied == nil ? "Copy an invite" : "Copied", systemImage: m.copied == nil ? "person.badge.plus" : "checkmark") } }
    var leave: some View { Button("Leave \(now.name)") { m.act(["leave"]) } }
}

/// Shown when you've copied an invite.
struct InviteOffer: View {
    @ObservedObject var m: Model
    var body: some View { if m.entering == nil, m.offer != nil || m.mayPaste {
        VStack(alignment: .leading, spacing: 6) {
            HStack { Label(m.offer != nil ? "You copied an invite" : "Did you copy an invite?", systemImage: "ticket").font(.headline); Spacer(minLength: 4); Button { m.offer = nil; m.mayPaste = false } label: { Image(systemName: "xmark") }.buttonStyle(.plain).accessibilityLabel("Dismiss") }
            Text("Only join people you know. They'll see your IP address.").font(.callout).fixedSize(horizontal: false, vertical: true)
            if let c = m.offer { Button(m.all.now.map { "Leave \($0.name) and join" } ?? "Join the party") { m.redeem(c) }.buttonStyle(.borderedProminent) }
            else { PasteButton(payloadType: String.self) { s in Task { @MainActor in m.pasted(s.first ?? "") } } }
        }.padding(10).frame(maxWidth: .infinity, alignment: .leading).background(Color.sun.opacity(0.28), in: RoundedRectangle(cornerRadius: 8))
    } }
}

/// Quiet on purpose: it waits here until you look, so it can't interrupt a game.
struct UpdateNote: View {
    @ObservedObject var m: Model
    var body: some View { if let v = m.update {
        HStack { Label("Version \(v) is available", systemImage: "arrow.down.circle"); Spacer(minLength: 4); Button("Download...") { m.getUpdate() }.controlSize(.small) }
            .padding(10).frame(maxWidth: .infinity, alignment: .leading).background(Color.sun.opacity(0.28), in: RoundedRectangle(cornerRadius: 8))
    } }
}
