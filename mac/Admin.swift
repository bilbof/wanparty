// Asking for your password. The request comes from the app, so macOS shows WAN Party's name and icon, and we never
// see the password. The approval covers one run of the helper and is thrown away straight after.
import Foundation
import Security

enum Admin {
    private typealias Run = @convention(c) (AuthorizationRef, UnsafePointer<CChar>, AuthorizationFlags, UnsafePointer<UnsafeMutablePointer<CChar>?>, UnsafeMutablePointer<UnsafeMutablePointer<FILE>?>?) -> OSStatus

    /// Blocks until the helper has finished, so don't call it on the main thread.
    @Sendable static func run(_ tool: String, _ args: [String], _ why: String) -> String? {
        // Swift hides this call because Apple prefers installed background services. Those need a paid developer
        // account and stay on your Mac, and this leaves nothing behind.
        guard let f = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "AuthorizationExecuteWithPrivileges") else { return "This version of macOS can't add the network interface from the app. Use Terminal: wanparty join NAME" }
        var auth: AuthorizationRef?
        guard AuthorizationCreate(nil, nil, [], &auth) == errAuthorizationSuccess, let auth else { return "macOS couldn't ask for your password." }
        defer { AuthorizationFree(auth, [.destroyRights]) }
        let asked: OSStatus = "system.privilege.admin".withCString { right in "prompt".withCString { name in why.withCString { text in
            var r = AuthorizationItem(name: right, valueLength: 0, value: nil, flags: 0)
            var p = AuthorizationItem(name: name, valueLength: strlen(text), value: UnsafeMutableRawPointer(mutating: text), flags: 0)
            return withUnsafeMutablePointer(to: &r) { r in withUnsafeMutablePointer(to: &p) { p in
                var rights = AuthorizationRights(count: 1, items: r), env = AuthorizationEnvironment(count: 1, items: p)
                return AuthorizationCopyRights(auth, &rights, &env, [.interactionAllowed, .extendRights, .preAuthorize], nil)
            } }
        } } }
        if asked == errAuthorizationCanceled { return "you cancelled the password request, so nothing was connected" }
        guard asked == errAuthorizationSuccess else { return "macOS didn't accept the password (error \(asked))" }
        var argv = args.map { strdup($0) } + [nil]
        defer { argv.forEach { free($0) } }
        var out: UnsafeMutablePointer<FILE>?
        let ran = unsafeBitCast(f, to: Run.self)(auth, tool, [], &argv, &out)
        guard ran == errAuthorizationSuccess, let out else { return "macOS couldn't start the helper (error \(ran))" }
        defer { fclose(out) }
        // The helper says nothing when all is well.
        var said = "", buf = [CChar](repeating: 0, count: 512)
        while fgets(&buf, 512, out) != nil { said += String(cString: buf) }
        said = said.trimmingCharacters(in: .whitespacesAndNewlines).replacingOccurrences(of: "\n", with: " ")
        return said.isEmpty ? nil : said
    }
}
