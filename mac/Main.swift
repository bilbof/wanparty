import AppKit
import Combine
import SwiftUI

@MainActor final class Delegate: NSObject, NSApplicationDelegate, NSWindowDelegate {
    let m = Model(), panel = NSPopover()
    var window: NSWindow?, item: NSStatusItem?, watch: [Any] = []

    func applicationDidFinishLaunching(_ n: Notification) {
        m.closePanel = { [weak self] in self?.panel.performClose(nil) }
        m.openWindow = { [weak self] in self?.open($0) }
        if m.mustInstall() { exit(0) }
        m.applyDock()
        NSApp.mainMenu = menu()
        let i = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        i.button?.target = self; i.button?.action = #selector(togglePanel); item = i
        let c = NSHostingController(rootView: Panel(m: m, open: { [weak self] in self?.open($0) })); c.sizingOptions = .preferredContentSize
        panel.contentViewController = c; panel.behavior = .transient; panel.animates = false
        // A click in another app doesn't reach us, so close on those too.
        if let w = NSEvent.addGlobalMonitorForEvents(matching: [.leftMouseDown, .rightMouseDown], handler: { [weak self] _ in Task { @MainActor in self?.panel.performClose(nil) } }) { watch.append(w) }
        watch.append(m.$all.map { "\($0.now != nil) \(!($0.now?.questions.isEmpty ?? true))" }.removeDuplicates().sink { [weak self] s in self?.item?.button?.image = menuIcon(on: s.hasPrefix("true"), question: s.hasSuffix("true")) })
        m.start()
        // Not when opened at login: only when you open it yourself.
        if NSAppleEventManager.shared().currentAppleEvent?.paramDescriptor(forKeyword: keyAEPropData)?.enumCodeValue != keyAELaunchedAsLogInItem { open(nil) }
    }
    func applicationDidBecomeActive(_ n: Notification) { m.lookForInvite() }
    /// A link can arrive before the app is ready, so wait for the first look at your parties.
    func application(_ a: NSApplication, open urls: [URL]) {
        guard let u = urls.first(where: { $0.scheme?.lowercased() == "wanparty" }) else { return }
        Task { for _ in 0..<50 where m.all.key.isEmpty { try? await Task.sleep(for: .milliseconds(100)) }; m.opened(u.absoluteString) }
    }
    func applicationShouldHandleReopen(_ a: NSApplication, hasVisibleWindows: Bool) -> Bool { open(nil); return false }
    func applicationShouldTerminateAfterLastWindowClosed(_ a: NSApplication) -> Bool { false }
    func applicationShouldTerminate(_ a: NSApplication) -> NSApplication.TerminateReply { Task { await m.leaveBeforeQuit(); a.reply(toApplicationShouldTerminate: true) }; return .terminateLater }

    @objc func togglePanel() {
        guard !panel.isShown, let b = item?.button else { panel.performClose(nil); return }
        m.lookForInvite()
        panel.show(relativeTo: b.bounds, of: b, preferredEdge: .minY)
        panel.contentViewController?.view.window?.makeKey()
    }
    func open(_ s: Section?) {
        panel.performClose(nil)
        if let s { m.section = s }
        if window == nil {
            let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 780, height: 560), styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
            w.title = "WAN Party"; w.isReleasedWhenClosed = false; w.delegate = self; w.contentView = NSHostingView(rootView: Main(m: m)); w.contentMinSize = NSSize(width: 680, height: 460); w.center(); w.setFrameAutosaveName("main")
            window = w
        }
        m.windowOpen = true
        front()
        // macOS can ignore the first request while the app is still joining the Dock, so ask again.
        for t in [0.1, 0.35] { DispatchQueue.main.asyncAfter(deadline: .now() + t) { if self.window?.isVisible == true, !(self.window?.isKeyWindow ?? false), NSApp.modalWindow == nil { self.front() } } }
    }
    private func front() {
        NSApp.activate(ignoringOtherApps: true); window?.makeKeyAndOrderFront(nil); window?.orderFrontRegardless()
    }
    func windowWillClose(_ n: Notification) { DispatchQueue.main.async { self.m.windowOpen = false } }
    @objc func openWindow() { open(nil) }

    /// Without this, copy and paste don't work in text fields.
    func menu() -> NSMenu {
        let bar = NSMenu()
        func add(_ title: String, _ items: [(String, Selector, String)]) { let i = NSMenuItem(), s = NSMenu(title: title); for (t, a, k) in items { s.addItem(withTitle: t, action: a, keyEquivalent: k) }; i.submenu = s; bar.addItem(i) }
        add("WAN Party", [("Settings...", #selector(openWindow), ","), ("Hide WAN Party", #selector(NSApplication.hide(_:)), "h"), ("Quit WAN Party", #selector(NSApplication.terminate(_:)), "q")])
        add("Edit", [("Undo", Selector(("undo:")), "z"), ("Cut", #selector(NSText.cut(_:)), "x"), ("Copy", #selector(NSText.copy(_:)), "c"), ("Paste", #selector(NSText.paste(_:)), "v"), ("Select All", #selector(NSText.selectAll(_:)), "a")])
        add("Window", [("Close", #selector(NSWindow.performClose(_:)), "w"), ("Minimize", #selector(NSWindow.performMiniaturize(_:)), "m")])
        return bar
    }
}

@main enum Entry {
    @MainActor static func main() {
        let a = CommandLine.arguments
        if a.count == 3, a[1] == "--icon" { icons(a[2]) } else if a.count == 3, a[1] == "--disk" { disk(a[2]) } else if a.count == 2, a[1] == "--test-invites" { Task { exit(await testInvites() == 0 ? 0 : 1) }; NSApplication.shared.run() } else if a.count == 4, a[1] == "--draw" { draw(a[2], a[3]) } else {
            let d = Delegate(); NSApplication.shared.delegate = d
            if a.count == 2, a[1] == "--test-uninstall" { Task { await testUninstall(d) } }
            if a.count == 2, a[1] == "--selftest" { Task { await selftest(d) } }
            withExtendedLifetime(d) { NSApplication.shared.run() }
        }
    }
    static func save(_ r: NSBitmapImageRep, _ path: String) { try? r.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: path)) }

    /// For the build: the app icon in every size, on Apple's grid (the tile is 824 of 1024 points).
    @MainActor static func icons(_ dir: String) {
        for (pt, scale) in [(16, 1), (16, 2), (32, 1), (32, 2), (128, 1), (128, 2), (256, 1), (256, 2), (512, 1), (512, 2)] {
            let px = CGFloat(pt * scale)
            let r = ImageRenderer(content: Logo(size: px * 824 / 1024).shadow(color: .black.opacity(0.28), radius: px * 0.012, y: px * 0.01).frame(width: px, height: px))
            if let c = r.cgImage { save(NSBitmapImageRep(cgImage: c), "\(dir)/icon_\(pt)x\(pt)\(scale == 2 ? "@2x" : "").png") }
        }
    }
    /// For the build: the disk image's background, in both resolutions.
    @MainActor static func disk(_ dir: String) {
        for s in [1, 2] { let r = ImageRenderer(content: DiskArt()); r.scale = CGFloat(s); if let c = r.cgImage { let b = NSBitmapImageRep(cgImage: c); b.size = DiskArt.size; save(b, "\(dir)/disk\(s == 2 ? "@2x" : "").png") } }
    }
    /// Presses the app's own buttons in a throwaway profile, and answers no instead of asking for a password.
    @MainActor static func selftest(_ d: Delegate) async {
        guard ProcessInfo.processInfo.environment["WANPARTY_HOME"] != nil else { print("Set WANPARTY_HOME to an empty folder first"); exit(2) }
        setvbuf(stdout, nil, _IONBF, 0)
        let m = d.m, dock = m.showInDock, told = m.explained; var bad = 0
        func expect(_ ok: Bool, _ what: String) { print(ok ? "ok  " : "BAD ", what); if !ok { bad += 1 } }
        func wait(_ s: Double = 0.4) async { try? await Task.sleep(for: .seconds(s)) }
        func until(_ f: () -> Bool) async { for _ in 0..<150 where !f() { await wait(0.1) } }
        await wait(1); m.explained = true; m.showInDock = false; m.authorize = { _, a, _ in a.count == 3 ? "test said no" : "wrong request" }
        for n in ["RaceNight", "race night 2"] { m.create(n); await until { m.child == nil }; await m.refresh(); expect(m.error == "Test said no.", "create \(n): \(m.error ?? "no error")") }
        expect(m.all.parties.map(\.name).sorted() == ["RaceNight", "race-night-2"], "parties saved: \(m.all.parties.map(\.name))")
        m.error = nil; m.join(m.all.parties[0]); await until { m.child == nil }; await wait(); expect(m.error == "Test said no.", "join gets as far as the password: \(m.error ?? "none")")
        m.create("RACENIGHT"); await until { m.child == nil }; await wait(); expect(m.error?.contains("already have a party") == true, "same name again: \(m.error ?? "none")")
        m.act(["party", "create", "--nonsense"]); await wait(1); expect(m.error?.hasPrefix("This is a bug in WAN Party") == true, "bad command: \(m.error ?? "none")")
        bad += await testInvites()
        expect(m.ran.contains { !$0.ok } && !m.report.contains(NSHomeDirectory()), "failures are on the Debug page, without your home folder")
        expect(d.window?.isVisible == true && NSApp.activationPolicy() == .regular, "window open: in the Dock and Cmd-Tab")
        m.showInDock = true; m.showInDock = false; await wait(); expect(d.window?.isVisible == true, "turning Dock off leaves the window open")
        d.window?.close(); await wait(); expect(NSApp.activationPolicy() == .accessory, "window closed: only in the menu bar")
        d.togglePanel(); await wait(); expect(d.panel.isShown && NSApp.activationPolicy() == .accessory, "panel opens from the menu bar")
        d.open(.general); await wait(1); expect(!d.panel.isShown && d.window?.isVisible == true && d.window?.isKeyWindow == true, "Settings closes the panel and comes to the front (panel \(d.panel.isShown), visible \(d.window?.isVisible ?? false), front \(d.window?.isKeyWindow ?? false), app active \(NSApp.isActive))")
        d.window?.close(); await wait(); d.togglePanel(); await wait()
        // A timer, because the box holds up everything else on the main thread while it's open.
        var seen = false
        RunLoop.main.add(Timer(timeInterval: 1, repeats: false) { _ in MainActor.assumeIsolated { seen = !d.panel.isShown && NSApp.modalWindow?.isVisible == true; NSApp.abortModal() } }, forMode: .common)
        _ = m.prompt("New party", "Self-test, closing by itself", "", "Create")
        expect(seen, "New party closes the panel and shows its box")
        m.showInDock = dock; m.explained = told
        print(bad == 0 ? "All good" : "\(bad) failed"); exit(bad == 0 ? 0 : 1)
    }
    /// Needs no window, and uses its own clipboard, so it can run while you're doing something else.
    @MainActor static func testInvites() async -> Int {
        var bad = 0
        func expect(_ ok: Bool, _ what: String) { print(ok ? "ok  " : "BAD ", what); if !ok { bad += 1 } }
        let m = Model(), was = m.usedInvite, body = String(repeating: "abcdefg", count: 11), code = "wanparty1" + body
        m.board = NSPasteboard.withUniqueName(); m.usedInvite = ""; defer { m.usedInvite = was; m.board.releaseGlobally() }
        func put(_ s: String) async { m.board.clearContents(); m.board.setString(s, forType: .string); m.lookForInvite(); try? await Task.sleep(for: .milliseconds(400)) }
        expect(Model.code(in: Model.message("wanparty friday", code + "\n")) == code && Model.code(in: "wanparty join \(code)") == code && Model.code(in: "WANPARTY://join/\(code)?x=1") == code, "finds the code in a message, a command and a link")
        expect(Model.code(in: "hello") == nil && Model.code(in: String(code.dropLast(3))) == nil && Model.code(in: code + "a") == nil, "ignores other text and damaged codes")
        m.readFreely = true
        await put("hello"); expect(m.offer == nil && !m.mayPaste, "says nothing about other text")
        await put(Model.message("friday", code)); expect(m.offer == code, "offers a copied invite")
        m.offer = nil; m.lookForInvite(); expect(m.offer == nil, "stays dismissed")
        m.usedInvite = code; await put(code); expect(m.offer == nil, "doesn't offer a used one"); m.usedInvite = ""
        m.all.key = String(repeating: "00", count: 32); await put("wanparty1" + String(repeating: "a", count: 77)); expect(m.offer == nil, "doesn't offer your own"); await put(code); expect(m.offer == code, "still offers a friend's")
        m.readFreely = false
        await put("hello"); expect(!m.mayPaste && m.offer == nil, "when macOS asks first: quiet about text")
        await put(Model.message("friday", code)); expect(m.mayPaste && m.offer == nil, "when macOS asks first: a Paste button, without reading")
        return bad
    }
    /// Runs the real uninstall, minus the questions, on a renamed copy with a throwaway home folder. Refuses anything else.
    @MainActor static func testUninstall(_ d: Delegate) async {
        guard Bundle.main.bundleIdentifier == "com.bilbof.wanparty.test", NSHomeDirectory().contains("/scratchpad/") else { print("only for the test copy"); exit(2) }
        let m = d.m, dir = NSHomeDirectory() + "/.config/wanparty"
        func list() -> String { ((try? FileManager.default.subpathsOfDirectory(atPath: NSHomeDirectory())) ?? []).filter { $0.contains("wanparty") && !$0.contains("Trash") }.sorted().joined(separator: ", ") }
        try? await Task.sleep(for: .seconds(1)); print("before:", list())
        m.authorize = { _, a, _ in print("asked for password:", a); return "no" }
        let done = await m.removeEverything(); print("removed:", done, m.error ?? ""); try? await Task.sleep(for: .seconds(5))
        print("data folder exists:", FileManager.default.fileExists(atPath: dir)); print("after:", list())
        do { try FileManager.default.trashItem(at: Bundle.main.bundleURL, resultingItemURL: nil); print("app to Trash: ok") } catch { print("app to Trash:", error) }
        m.forgetSettings(); print("settings left:", UserDefaults.standard.persistentDomain(forName: "com.bilbof.wanparty.test") ?? [:]); exit(0)
    }
    /// For checking the design: draws every page from a saved state, without opening the app.
    @MainActor static func draw(_ state: String, _ out: String) {
        guard let d = FileManager.default.contents(atPath: state), let s = try? JSONDecoder().decode(Everything.self, from: d) else { print("bad state"); return }
        _ = NSApplication.shared
        setenv("WANPARTY_HOME", NSTemporaryDirectory() + "wanparty-draw", 1) // never your own data
        if let v = ProcessInfo.processInfo.environment["DRAW_UPDATE"] { UserDefaults.standard.register(defaults: ["latest": v]) }
        let m = Model(); m.all = s
        let start = Date()
        for i in 0..<100 { for (k, p) in (s.now?.members.filter(\.here) ?? []).enumerated() { let w = sin(Double(i) / 7 + Double(k)); m.samples.append(Sample(at: start.addingTimeInterval(Double(i - 100)), name: p.name, ms: (p.ms ?? 50) + Int(w * 6), got: 21000 + w * 4000, sent: 14000 - w * 3000)) } }
        m.ran = [Ran(what: "join --ui -- friday", ok: true, said: "Started"), Ran(what: "add network interface 198.18.94.136", ok: true, said: "Added"), Ran(what: "engine", ok: true, said: "sam is here"), Ran(what: "app --party friday allow /missing", ok: false, said: "Error: no app called '/missing' here.")]
        m.checks = "ok    Relay                 reachable, so friends can find you\nok    UDP                   works\nCHECK Direct connections    harder: this router uses a new port for every destination"
        m.events = [Event(at: 1798707600, party: "friday", text: "You allowed paintparty (/Applications/paintparty)"), Event(at: 1798707500, party: "friday", text: "sam: direct, 176 ms"), Event(at: 1798707490, party: "friday", text: "sam is here"), Event(at: 1798707400, party: "friday", text: "You joined")]
        m.network = [Event(at: 1798718955, party: "friday", text: "sam: route 4 in use: 203.x.x.9:41234"), Event(at: 1798718954, party: "friday", text: "sam: nothing arrived for 4.2 seconds. Now relayed"), Event(at: 1798718953, party: "friday", text: "sam: route 3 closed after 412.0 s: 203.x.x.9:50872, 298 ms, 8120 packets out, 7994 in, 31 lost")]
        func shot(_ v: some View, _ name: String, _ size: NSSize?) { for dark in [false, true] {
            let h = NSHostingView(rootView: v.background(Color(nsColor: .windowBackgroundColor))); h.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
            h.frame = NSRect(origin: .zero, size: size ?? h.fittingSize)
            let w = NSWindow(contentRect: h.frame, styleMask: .borderless, backing: .buffered, defer: false); w.appearance = h.appearance; w.contentView = h
            RunLoop.current.run(until: Date().addingTimeInterval(0.25)); h.layoutSubtreeIfNeeded()
            let r = h.bitmapImageRepForCachingDisplay(in: h.bounds)!; h.cacheDisplay(in: h.bounds, to: r); save(r, "\(out)/\(name)-\(dark ? "dark" : "light").png")
        } }
        shot(Panel(m: m, open: { _ in }), "panel", nil)
        let was = m.all.now; m.all.now = nil; shot(Panel(m: m, open: { _ in }), "panel-out", nil); m.all.now = was
        m.all.now?.members = []; m.all.now?.apps = []; shot(Panel(m: m, open: { _ in }), "panel-alone", nil); for s in [Section.overview, .parties] { m.section = s; shot(Main(m: m), "alone-\(s.rawValue.lowercased())", NSSize(width: 780, height: 600)) }; m.all.now = was
        m.all.now = nil; m.offer = "x"; m.section = .overview; shot(Panel(m: m, open: { _ in }), "panel-offer", nil); shot(Main(m: m), "offer", NSSize(width: 780, height: 600)); m.offer = nil; m.mayPaste = true; shot(Panel(m: m, open: { _ in }), "panel-paste", nil); m.mayPaste = false; m.all.now = was
        for s in Section.allCases { m.section = s; shot(Main(m: m), s.rawValue.lowercased(), NSSize(width: 780, height: 600)) }
        for (on, q) in [(false, false), (true, false), (true, true)] { if let t = menuIcon(on: on, question: q).tiffRepresentation, let r = NSBitmapImageRep(data: t) { save(r, "\(out)/menu-\(on)-\(q).png") } }
    }
}
