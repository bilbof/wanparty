// The picture behind the icons in the disk image: the window is an Ethernet port, with its pins along the top.
import SwiftUI

struct DiskArt: View {
    static let size = CGSize(width: 660, height: 440)
    var body: some View {
        ZStack(alignment: .topLeading) {
            LinearGradient(colors: [Color(hex: 0xFFDB57), Color(hex: 0xFFBE22)], startPoint: .top, endPoint: .bottom)
            Circle().fill(Color(hex: 0xFFE88F)).frame(width: 210, height: 210).position(x: 165, y: 222)
            Circle().fill(Color(hex: 0xFFE88F)).frame(width: 210, height: 210).position(x: 495, y: 222)
            ForEach(0..<8, id: \.self) { i in
                UnevenRoundedRectangle(bottomLeadingRadius: 7, bottomTrailingRadius: 7).fill(i == 2 ? .white : Color(hex: lights[i])).frame(width: 34, height: [44, 30, 38, 24, 28, 42, 32, 46][i]).offset(x: 54 + CGFloat(i) * 74)
            }
            VStack(spacing: 3) {
                Text("Join the party").font(.system(size: 30, weight: .black, design: .rounded))
                Text("Drag WAN Party into Applications").font(.system(size: 15, weight: .semibold, design: .rounded))
            }.foregroundStyle(Color.ink).frame(width: 660).offset(y: 58)
            cable.stroke(Color.ink, style: StrokeStyle(lineWidth: 13, lineCap: .round))
            cable.stroke(Color(hex: 0x2F7FD1), style: StrokeStyle(lineWidth: 8, lineCap: .round))
            ForEach(0..<5, id: \.self) { i in
                let p = cable.trimmedPath(from: 0, to: 0.08 + 0.2 * CGFloat(i)).currentPoint ?? .zero
                Circle().fill(Color(hex: lights[[0, 2, 3, 6, 7][i]])).overlay(Circle().stroke(Color.ink, lineWidth: 2)).frame(width: 14, height: 14).position(p)
            }
            plug.offset(x: 374, y: 207)
            Path { p in p.move(to: CGPoint(x: 0, y: 352)); p.addQuadCurve(to: CGPoint(x: 660, y: 352), control: CGPoint(x: 330, y: 322)); p.addLine(to: CGPoint(x: 660, y: 440)); p.addLine(to: CGPoint(x: 0, y: 440)); p.closeSubpath() }.fill(Color.ink)
            VStack(spacing: 4) {
                Text("First time you open it, macOS will say it can't check the app.").fontWeight(.bold)
                Text("Go to System Settings > Privacy & Security and click Open Anyway.")
            }.font(.system(size: 13, design: .rounded)).foregroundStyle(.white).frame(width: 660).offset(y: 366)
        }.frame(width: Self.size.width, height: Self.size.height).clipped()
    }
    var cable: Path { Path { p in p.move(to: CGPoint(x: 238, y: 236)); p.addCurve(to: CGPoint(x: 380, y: 221), control1: CGPoint(x: 290, y: 300), control2: CGPoint(x: 318, y: 176)) } }
    /// The plug on the end, pointing at the Applications folder.
    var plug: some View {
        ZStack(alignment: .topLeading) {
            Path { p in p.move(to: CGPoint(x: 44, y: 2)); p.addLine(to: CGPoint(x: 6, y: -9)) }.stroke(Color.ink, style: StrokeStyle(lineWidth: 8, lineCap: .round))
            Path { p in p.move(to: CGPoint(x: 44, y: 2)); p.addLine(to: CGPoint(x: 6, y: -9)) }.stroke(Color(hex: 0xC9D6E4), style: StrokeStyle(lineWidth: 4, lineCap: .round))
            UnevenRoundedRectangle(topLeadingRadius: 9, bottomLeadingRadius: 9, bottomTrailingRadius: 3, topTrailingRadius: 3).fill(Color(hex: 0xEAF1F8)).overlay(UnevenRoundedRectangle(topLeadingRadius: 9, bottomLeadingRadius: 9, bottomTrailingRadius: 3, topTrailingRadius: 3).stroke(Color.ink, lineWidth: 2.5)).frame(width: 56, height: 28)
            Capsule().fill(Color(hex: 0x2F7FD1)).frame(width: 24, height: 9).offset(x: 1, y: 10)
            ForEach(0..<4, id: \.self) { i in Rectangle().fill(Color(hex: 0xE0A100)).frame(width: 22, height: 3).offset(x: 32, y: 5 + CGFloat(i) * 5) }
        }
    }
}
