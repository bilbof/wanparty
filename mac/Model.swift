// What the app knows, and the buttons' actions. All the work is done by the `wanparty` program next to this
// one in the bundle, which is the same one you can use in Terminal.
import AppKit
import ServiceManagement
import SwiftUI

struct Everything: Codable { var version = "", me = "", key = "", dir = ""; var parties: [Party] = []; var friends: [Person] = []; var now: Now? }
struct Person: Codable, Identifiable { var name: String; var key: String; var called: String?; var id: String { key } }
struct Party: Codable, Identifiable { var name: String; var members: [Person]; var removed: [Person]; var apps: [AppRule]; var id: String { name }
    var people: String { members.isEmpty ? "Just you" : members.map(\.name).joined(separator: ", ") } }
struct Now: Codable { var name: String; var me: String; var ip: String; var secs: Int; var members: [Member]; var apps: [AppRule]; var questions: [Question]
    var here: Int { members.filter(\.here).count } }
struct Member: Codable, Identifiable { var name: String; var key: String; var ip: String; var here: Bool; var direct: Bool; var ms: Int?; var lost: Double?; var sent: Int; var got: Int; var blocked: Int; var freezes: Int?; var longest: Double?; var silent: Double?; var id: String { key }
    var stuck: Bool { here && (silent ?? 0) > 2 }
    var route: String { !here ? "Not here" : stuck ? "Frozen \(Int(silent ?? 0)) s" : ms == 0 || ms == nil ? "Connecting" : "\(ms!) ms" } }
struct AppRule: Codable, Identifiable { var name: String; var path: String; var allowed: Bool; var ports: [String]; var id: String { path } }
struct Question: Codable, Identifiable { var id: Int; var title: String; var facts: [String]; var means: String; var yes: String }
struct Event: Codable { var at: Int; var party: String; var text: String }
struct Ran: Identifiable { let id = UUID(); var at = Date(); var what: String; var ok: Bool; var said: String }
struct Sample: Identifiable { let id = UUID(); var at: Date; var name: String; var ms: Int?; var got: Double; var sent: Double }

@MainActor final class Model: ObservableObject {
    @Published var all = Everything()
    @Published var samples: [Sample] = []
    @Published var events: [Event] = []
    @Published var entering: String?
    @Published var error: String?
    @Published var copied: String?
    @Published var section: Section = .overview
    @AppStorage("lastParty") var lastParty = ""
    @AppStorage("dockAlways") var showInDock = false { didSet { applyDock() } }
    @AppStorage("choseHelper") var explained = false
    @Published var ran: [Ran] = []
    @Published var checks: String?
    @Published var checking = false
    var windowOpen = false { didSet { applyDock() } }
    var closePanel: () -> Void = {}
    var openWindow: (Section) -> Void = { _ in }
    /// Asks for the password and runs the helper. Gives back what went wrong, if anything.
    var authorize: @Sendable (_ tool: String, _ args: [String], _ why: String) -> String? = Admin.run
    private(set) var child: Process?
    private var asked = Set<Int>()
    private var created = false
    @Published var offer: String?
    @Published var network: [Event] = []
    @Published var mayPaste = false
    @AppStorage("usedInvite") var usedInvite = "" // works once, so don't offer it again
    var board = NSPasteboard.general, readFreely: Bool? // the self-test uses its own
    private var looked = -1, redeeming: String?
    @Published private(set) var removing = false
    private var before: (at: Date, bytes: [String: (Int, Int)])?
    let tool = Bundle.main.bundleURL.appendingPathComponent("Contents/MacOS/wanparty")

    /// The party offered first: the last one you were in.
    var next: Party? { all.parties.first { $0.name == lastParty } ?? all.parties.first }

    func start() { Task { await watchForUpdates() }; Task { while true { await refresh(); try? await Task.sleep(for: .seconds(all.now != nil || entering != nil ? 1 : 4)) } } }

    func refresh() async {
        if removing { return } // asking the engine would create its folder again
        let r = await run(["state"])
        guard let s = try? JSONDecoder().decode(Everything.self, from: Data(r.out.utf8)) else { note("state", false, r.err.isEmpty ? "Unexpected answer: \(r.out.prefix(300))" : r.err); return }
        if s.now?.name != all.now?.name { samples = []; before = nil; asked = [] }
        all = s
        // A new party is no use alone, so show how to invite someone.
        if created, s.now != nil { created = false; openWindow(.overview) }
        if let n = s.now { entering = nil; if lastParty != n.name { lastParty = n.name }; measure(n) }
        if section == .activity { await loadEvents() }
        if section == .debug && windowOpen { await loadNetwork() }
        if let q = s.now?.questions.first(where: { !asked.contains($0.id) }) { asked.insert(q.id); await ask(q) }
    }
    func loadNetwork() async { if let d = await run(["log", "--network", "--json", "-n", "150"]).out.data(using: .utf8), let e = try? JSONDecoder().decode([Event].self, from: d) { network = e.reversed() } }
    func loadEvents() async { if let d = await run(["log", "--json", "-n", "300"]).out.data(using: .utf8), let e = try? JSONDecoder().decode([Event].self, from: d) { events = e.reversed() } }

    /// Turns running totals into speeds, keeping the last two minutes.
    private func measure(_ n: Now) {
        let t = Date(), bytes = Dictionary(n.members.map { ($0.key, ($0.got, $0.sent)) }, uniquingKeysWith: { a, _ in a })
        if let b = before {
            let dt = max(t.timeIntervalSince(b.at), 0.2)
            for m in n.members { let o = b.bytes[m.key] ?? (m.got, m.sent); samples.append(Sample(at: t, name: m.name, ms: m.here && (m.ms ?? 0) > 0 ? m.ms : nil, got: Double(max(0, m.got - o.0)) / dt, sent: Double(max(0, m.sent - o.1)) / dt)) }
        }
        before = (t, bytes)
        samples.removeAll { t.timeIntervalSince($0.at) > 120 }
    }

    /// Runs one short command and gives back what it printed.
    @discardableResult func run(_ args: [String]) async -> (ok: Bool, out: String, err: String) {
        let tool = self.tool
        return await Task.detached {
            let p = Process(), o = Pipe(), e = Pipe()
            p.executableURL = tool; p.arguments = args; p.standardOutput = o; p.standardError = e; p.standardInput = FileHandle.nullDevice
            do { try p.run() } catch { return (false, "", error.localizedDescription) }
            let out = String(decoding: o.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
            let err = String(decoding: e.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
            p.waitUntilExit()
            return (p.terminationStatus == 0, out, err)
        }.value
    }
    func act(_ args: [String]) { Task { let r = await run(args); note(args.joined(separator: " "), r.ok, r.ok ? r.out : r.err); if !r.ok { error = tidy(r.err) }; await refresh() } }

    /// For the Debug page. Invite codes are secrets, so they're cut short.
    func note(_ what: String, _ ok: Bool, _ said: String) {
        let hide = { (s: String) in s.replacingOccurrences(of: "wanparty1[a-z0-9]{6,}", with: "wanparty1...", options: .regularExpression).replacingOccurrences(of: NSHomeDirectory(), with: "~").trimmingCharacters(in: .whitespacesAndNewlines) }
        let n = Ran(what: hide(what), ok: ok, said: hide(said))
        if let l = ran.last, l.what == n.what, l.said == n.said, !ok { return }
        ran.append(n); if ran.count > 200 { ran.removeFirst() }
    }
    // ---- updates ----
    static let site = URL(string: "https://wanparty.bilbof.com")!
    @AppStorage("checkUpdates") var checkUpdates = true
    @AppStorage("latest") private var latest = ""
    @AppStorage("lookedForUpdate") private var lookedAt = 0.0
    @Published var updateSaid: String?
    /// The newer version, if the last look found one.
    var update: String? { !latest.isEmpty && !all.version.isEmpty && latest.compare(all.version, options: .numeric) == .orderedDescending ? latest : nil }
    /// Once a day, and only a note in the app: never a window over your game.
    func watchForUpdates() async { while true { if checkUpdates, Date().timeIntervalSince1970 - lookedAt > 86400 { await lookForUpdate() }; try? await Task.sleep(for: .seconds(3600)) } }
    func lookForUpdate(asked: Bool = false) async {
        struct Latest: Codable { var latest: String }
        if asked { updateSaid = "Checking..." }
        let r = await run(["update", "--json"])
        if let l = try? JSONDecoder().decode(Latest.self, from: Data(r.out.utf8)) { latest = l.latest; lookedAt = Date().timeIntervalSince1970 } else { note("update", false, r.err) }
        if asked { updateSaid = !r.ok ? "Couldn't check. Try again later." : update.map { "\($0) is available." } ?? "You have the newest version." }
    }
    func getUpdate() { NSWorkspace.shared.open(Self.site) }

    func check() { checking = true; Task { let r = await run(["check"]); checks = r.ok ? r.out : tidy(r.err); checking = false } }
    /// Everything needed to see why a game froze. The engine already hides most of each address.
    var connections: String {
        (all.now?.members ?? []).map { "\($0.name): \($0.direct ? "direct" : "relayed"), \($0.route), \(String(format: "%.1f", $0.lost ?? 0))% lost, froze \($0.freezes ?? 0) times, longest \(String(format: "%.1f", $0.longest ?? 0)) s\n" }.joined()
        + network.reversed().map { "\(Date(timeIntervalSince1970: Double($0.at)).formatted(.iso8601))  \($0.text)\n" }.joined() + "\n"
    }
    var report: String {
        "WAN Party \(all.version), macOS \(ProcessInfo.processInfo.operatingSystemVersionString)\n\n" + (checks.map { $0 + "\n" } ?? "") + connections + ran.map { "\($0.at.formatted(.iso8601))  \($0.ok ? "ok    " : "FAILED")  \($0.what)\n" + $0.said.split(separator: "\n").map { "    \($0)\n" }.joined() }.joined()
    }

    /// Going into a party keeps running until you leave.
    func enter(_ args: [String], _ label: String) {
        guard child == nil else { return }
        if !explained {
            let text = "WAN Party adds a virtual network for your games while you're in a party. macOS needs your password for that.\n\nAsk Once installs a small helper that can only do this one job. You can remove it in Settings. Ask Every Time installs nothing.\n\nmacOS may also ask to accept incoming connections, so friends can reach the games you allow."
            let choice = alert("Your password", text, ["Ask Once", "Ask Every Time", "Cancel"])
            guard choice == 0 || choice == 1 else { return }
            explained = true
            if choice == 0 && !helperInstalled { setHelper(true) { self.enter(args, label) }; return }
        }
        error = nil; entering = label
        let p = Process(), e = Pipe(), o = Pipe(), i = Pipe()
        p.executableURL = tool; p.arguments = args; p.standardInput = i; p.standardOutput = o; p.standardError = e
        let what = args.joined(separator: " ")
        o.fileHandleForReading.readabilityHandler = { h in
            let d = h.availableData
            if d.isEmpty { h.readabilityHandler = nil; return }
            let lines = String(decoding: d, as: UTF8.self).split(separator: "\n").map(String.init)
            Task { @MainActor in for l in lines { self.heard(l, i.fileHandleForWriting) } }
        }
        p.terminationHandler = { p in
            let err = String(decoding: e.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self), ok = p.terminationStatus == 0
            Task { @MainActor in self.child = nil; self.entering = nil; self.created = false; self.note(what, ok, ok ? "Ended normally" : err); if !ok { self.error = self.tidy(err) }; await self.refresh() }
        }
        do { try p.run(); child = p; note(what, true, "Started") } catch { entering = nil; note(what, false, error.localizedDescription); self.error = error.localizedDescription }
    }
    /// The engine asks for its network interface this way. Anything else it says is kept for the Debug page.
    private func heard(_ line: String, _ back: FileHandle) {
        if line.hasPrefix("You've joined '"), let c = redeeming { usedInvite = c; redeeming = nil }
        let w = line.components(separatedBy: "\t")
        guard w.count == 4, w[0] == "adapter" else { if !line.trimmingCharacters(in: .whitespaces).isEmpty { note("engine", true, line) }; return }
        let ask = authorize, tool = self.tool.path, why = "It will add a virtual network for the party '\(w[3])'. The network is removed when you leave."
        Task.detached {
            let problem = ask(tool, ["adapter-helper", w[1], w[2]], why)
            await MainActor.run { self.note("add network interface \(w[2])", problem == nil, problem ?? "Added") }
            try? back.write(contentsOf: Data(((problem ?? "") + "\n").utf8))
        }
    }
    func join(_ p: Party) { enter(["join", "--ui", "--", p.name], p.name) }
    func create(_ name: String) { created = true; enter(["party", "create", "--ui", "--", name], name) }
    func create() { if let n = prompt("New party", "Give it a name. Then invite friends to it.", "", "Create") { create(n) } }
    /// The code inside a link or a whole message. Always this long, so a cut-off one isn't taken for an invite.
    static func code(in s: String) -> String? { s.range(of: "wanparty1[a-z2-7]{77}(?![a-z0-9])", options: [.regularExpression, .caseInsensitive]).map { s[$0].lowercased() } }
    static func message(_ party: String, _ code: String) -> String { "Join my party '\(party)' on WAN Party! This works once, while I'm in the party.\n\nhttps://wanparty.bilbof.com/join#\(code.trimmingCharacters(in: .whitespacesAndNewlines))\n\nIf the link doesn't open, copy this whole message and then open WAN Party." }
    func useInvite() {
        guard let s = prompt("Join with an invite", "Paste the message or link your friend sent you.", offer ?? "", "Join") else { return }
        if let c = Self.code(in: s) { redeem(c) } else { error = s.contains("wanparty1") ? "That invite is cut short. Copy the whole message and try again." : "That doesn't look like an invite. Copy the whole message your friend sent you." }
    }
    /// From a wanparty:// link. Any web page can open one, so it never joins without asking.
    func opened(_ link: String) {
        guard let c = Self.code(in: link) else { error = "That link isn't a complete invite. Ask your friend for a new one."; openWindow(.overview); return }
        guard child == nil || all.now != nil else { return }
        if isMine(c) { error = "That's your own invite. Send it to a friend."; openWindow(.overview); return }
        let leaving = all.now.map { " You'll leave '\($0.name)' first." } ?? ""
        if alert("Join your friend's party?", "Only join people you know. They'll see your IP address and the name '\(all.me)'.\(leaving)", ["Join", "Cancel"]) == 0 { redeem(c) }
    }
    /// You can only be in one party, so this leaves the current one first.
    func redeem(_ code: String) { Task {
        if all.now != nil { await run(["leave"]); for _ in 0..<50 where all.now != nil || child != nil { try? await Task.sleep(for: .milliseconds(100)); await refresh() } }
        redeeming = code; offer = nil
        enter(["join", "--ui", "--", code], "your friend's party")
    } }
    /// Your own key is the first part of every invite you make.
    func isMine(_ code: String) -> Bool {
        let letters = Array("abcdefghijklmnopqrstuvwxyz234567"); var bits = 0, n = 0, out = ""
        for h in all.key { guard let v = h.hexDigitValue else { return false }; bits = (bits << 4 | v) & 0xfff; n += 4; if n >= 5 { n -= 5; out.append(letters[(bits >> n) & 31]) } }
        return all.key.count == 64 && code.dropFirst(9).hasPrefix(out)
    }

    // ---- an invite on the clipboard ----
    /// Looks only when you open WAN Party or switch to it, and only once for each thing you copy. If macOS would
    /// interrupt you to ask, it only checks for a link, which reveals nothing, and shows a Paste button instead.
    func lookForInvite() {
        guard board.changeCount != looked else { return }
        looked = board.changeCount; offer = nil; mayPaste = false
        guard #available(macOS 15.4, *), !(readFreely ?? (board.accessBehavior == .alwaysAllow)) else { consider(board.string(forType: .string)); return }
        let at = looked
        Task { if let found = try? await board.detectedPatterns(for: [\.links]), !found.isEmpty, at == looked { mayPaste = true } }
    }
    func consider(_ text: String?) {
        guard let c = text.flatMap(Self.code), c != usedInvite, !isMine(c) else { offer = nil; return }
        offer = c
    }
    func pasted(_ s: String) { mayPaste = false; consider(s); if let c = offer { redeem(c) } else { error = "That doesn't look like an invite you can use. Copy the whole message your friend sent you." } }

    /// One readable sentence from whatever the engine printed. The rest is on the Debug page.
    func tidy(_ s: String) -> String {
        let l = s.split(separator: "\n").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
        var e = l.first { $0.lowercased().hasPrefix("error: ") }.map { String($0.dropFirst(7)) } ?? l.first ?? "WAN Party stopped without saying why."
        if let c = l.firstIndex(of: "Caused by:"), c + 1 < l.count { e += " (\(l[l.count - 1]))" }
        if s.contains("--help") { e = "This is a bug in WAN Party: \(e)" }
        return e.prefix(1).uppercased() + e.dropFirst() + (e.hasSuffix(".") || e.hasSuffix(")") ? "" : ".")
    }

    func invite() { Task {
        let r = await run(["tell", "code"])
        guard r.ok, r.out.hasPrefix("wanparty1") else { error = "Couldn't make an invite."; return }
        // Works pasted whole: "Use an invite..." finds the code in it.
        copy(Self.message(all.now?.name ?? "", r.out), "Invite copied. Send it to one friend.")
    } }
    func copy(_ s: String, _ note: String) {
        NSPasteboard.general.clearContents(); NSPasteboard.general.setString(s, forType: .string)
        looked = NSPasteboard.general.changeCount; offer = nil; mayPaste = false
        copied = note
        Task { try? await Task.sleep(for: .seconds(5)); if copied == note { copied = nil } }
    }

    func answer(_ q: Question, _ yes: Bool) { act(["tell", "answer", "\(q.id)", yes ? "yes" : "no"]) }
    func ask(_ q: Question) async {
        // The safe choice is the default, so pressing Return in a hurry allows nothing.
        let yes = alert(q.title, (q.facts + ["", q.means]).joined(separator: "\n"), ["Don't \(q.yes)", q.yes]) == 1
        await run(["tell", "answer", "\(q.id)", yes ? "yes" : "no"])
        await refresh()
    }

    // ---- small windows ----
    private func alert(_ title: String, _ text: String, _ buttons: [String], _ field: NSTextField? = nil) -> Int {
        closePanel() // or it would cover this
        let a = NSAlert(); a.messageText = title; a.informativeText = text; a.icon = NSApp.applicationIconImage
        buttons.forEach { a.addButton(withTitle: $0) }
        if let field { a.accessoryView = field; a.window.initialFirstResponder = field }
        NSApp.activate(ignoringOtherApps: true)
        return a.runModal().rawValue - NSApplication.ModalResponse.alertFirstButtonReturn.rawValue
    }
    func prompt(_ title: String, _ text: String, _ initial: String, _ ok: String, empty: Bool = false) -> String? {
        let f = NSTextField(frame: NSRect(x: 0, y: 0, width: 240, height: 24)); f.stringValue = initial
        let yes = alert(title, text, [ok, "Cancel"], f) == 0, s = f.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
        return yes && (empty || !s.isEmpty) ? s : nil
    }
    func confirm(_ title: String, _ text: String, _ ok: String, _ args: [String]) { if alert(title, text, ["Cancel", ok]) == 1 { act(args) } }

    // ---- the Mac side ----
    var helperInstalled: Bool { FileManager.default.fileExists(atPath: "/Library/LaunchDaemons/com.bilbof.wanparty.helper.plist") }
    /// Installing or removing the helper that saves typing your password every time. Asks for it this once.
    func setHelper(_ on: Bool, then: @escaping () -> Void = {}) {
        let ask = authorize, tool = self.tool.path, args = on ? ["adapter-install", "\(getuid())"] : ["adapter-remove"]
        let why = on ? "It will install a small helper that adds WAN Party's virtual network, so you aren't asked for your password each time you join." : "It will remove the helper it installed."
        Task {
            let problem = await Task.detached { ask(tool, args, why) }.value
            note(on ? "install helper" : "remove helper", problem == nil, problem ?? "Done")
            if let problem { error = tidy("Error: " + problem) } else { then() }
            objectWillChange.send()
        }
    }
    /// Opened from the disk image or Downloads, macOS runs it from a temporary place where it can't work properly.
    func mustInstall() -> Bool {
        let p = Bundle.main.bundlePath
        guard p.hasPrefix("/Volumes/") || p.contains("/AppTranslocation/") else { return false }
        _ = alert("Move WAN Party to Applications first", "Drag WAN Party into your Applications folder, then open it from there.", ["OK"])
        return true
    }
    /// Like Tailscale: while the window is open, WAN Party is in the Dock and Cmd-Tab like any app.
    func applyDock() {
        let want: NSApplication.ActivationPolicy = showInDock || windowOpen ? .regular : .accessory
        if NSApp.activationPolicy() != want { NSApp.setActivationPolicy(want) }
    }
    var atLogin: Bool {
        get { SMAppService.mainApp.status == .enabled }
        set { do { if newValue { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() } } catch { self.error = "macOS didn't allow that: \(error.localizedDescription)" }; objectWillChange.send() }
    }
    /// Quitting leaves the party if this app went into it. One started in Terminal is left alone.
    /// Everything WAN Party put on this Mac. Whatever needs a password goes first, so cancelling that changes nothing.
    func uninstall() {
        guard alert("Uninstall WAN Party?", "This leaves any party you're in and removes the app, its helper, your settings, and your key, friends, parties and log from this Mac.\n\nIt can't be undone. If you come back, you'll be a new person and need new invites. Friends keep you in their lists until they remove you.", ["Cancel", "Uninstall"]) == 1 else { return }
        Task { if await removeEverything() { finish() } }
    }
    func removeEverything() async -> Bool {
        removing = true
        let files = FileManager.default, ours = "WAN Party.app/Contents/MacOS/wanparty"
        func isOurs(_ link: String) -> Bool { (try? files.destinationOfSymbolicLink(atPath: link))?.hasSuffix(ours) == true }
        if helperInstalled || isOurs("/usr/local/bin/wanparty") {
            let ask = authorize, tool = self.tool.path
            if let problem = await Task.detached(operation: { ask(tool, ["adapter-remove", "--all"], "It will remove WAN Party's helper and Terminal command.") }).value {
                note("uninstall", false, problem); error = "Nothing was removed. " + tidy("Error: " + problem); removing = false; return false
            }
        }
        // It refuses while the party is still closing, so give that up to five seconds.
        await run(["leave"])
        var r = await run(["uninstall", "--data-only"])
        for _ in 0..<50 where !r.ok || child != nil { try? await Task.sleep(for: .milliseconds(100)); r = await run(["uninstall", "--data-only"]) }
        note("uninstall", r.ok, r.ok ? r.out : r.err)
        guard r.ok else { error = "Your data couldn't be removed. " + tidy(r.err); removing = false; return false }
        if atLogin { try? await SMAppService.mainApp.unregister() }
        let link = NSHomeDirectory() + "/.local/bin/wanparty"
        if isOurs(link) { try? files.removeItem(atPath: link) }
        return true
    }
    /// The app itself goes last, to the Trash like any other app.
    private func finish() {
        let app = Bundle.main.bundleURL
        do { try FileManager.default.trashItem(at: app, resultingItemURL: nil); _ = alert("WAN Party is uninstalled", "The app is in the Trash. Everything else is deleted.", ["OK"]) }
        catch { _ = alert("One thing left to do", "Everything else is deleted, but macOS didn't let WAN Party move itself. Drag it from Applications to the Trash.", ["Show WAN Party"]); NSWorkspace.shared.activateFileViewerSelecting([app]) }
        forgetSettings()
        exit(0) // not a normal quit, which would save settings again
    }
    func forgetSettings() {
        guard let id = Bundle.main.bundleIdentifier else { return }
        UserDefaults.standard.removePersistentDomain(forName: id); CFPreferencesAppSynchronize(id as CFString)
        // macOS writes an empty file back a few seconds later, so delete it after that.
        let p = Process(); p.executableURL = URL(fileURLWithPath: "/bin/sh")
        p.arguments = ["-c", "sleep 15; rm -f \"$1\"", "sh", NSHomeDirectory() + "/Library/Preferences/\(id).plist"]
        try? p.run()
    }
    func leaveBeforeQuit() async { if child != nil { await run(["leave"]); for _ in 0..<40 where child != nil { try? await Task.sleep(for: .milliseconds(100)) } } }
}
