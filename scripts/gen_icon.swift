// Renders the zpX application icon (vector, CoreGraphics) into PNG sizes,
// an .iconset directory and raw RGBA dumps for ICO packing.
//
// Usage: swift scripts/gen_icon.swift <out-dir>

import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

let outDir = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "."
try FileManager.default.createDirectory(atPath: outDir, withIntermediateDirectories: true)

func color(_ hex: UInt32, _ alpha: CGFloat = 1.0) -> CGColor {
    let r = CGFloat((hex >> 16) & 0xFF) / 255.0
    let g = CGFloat((hex >> 8) & 0xFF) / 255.0
    let b = CGFloat(hex & 0xFF) / 255.0
    return CGColor(colorSpace: CGColorSpaceCreateDeviceRGB(), components: [r, g, b, alpha])!
}

func gradient(_ stops: [(CGFloat, UInt32, CGFloat)]) -> CGGradient {
    let colors = stops.map { color($0.1, $0.2) } as CFArray
    let locations = stops.map { $0.0 }
    return CGGradient(colorsSpace: CGColorSpaceCreateDeviceRGB(), colors: colors, locations: locations)!
}

/// Draws the icon into a CGContext whose bitmap is `size` x `size`.
/// All coordinates are expressed on a 1024x1024 canvas with the origin at
/// the top-left.
func drawIcon(_ ctx: CGContext, _ size: Int) {
    let s = CGFloat(size) / 1024.0
    ctx.saveGState()
    ctx.translateBy(x: 0, y: CGFloat(size))
    ctx.scaleBy(x: s, y: -s)
    ctx.setAllowsAntialiasing(true)
    ctx.setShouldAntialias(true)
    ctx.interpolationQuality = .high

    // ---- Background tile -------------------------------------------------
    let tile = CGRect(x: 72, y: 68, width: 880, height: 880)
    let tileRadius: CGFloat = 214
    let tilePath = CGPath(roundedRect: tile, cornerWidth: tileRadius, cornerHeight: tileRadius, transform: nil)

    // Soft drop shadow under the tile.
    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: -18), blur: 30, color: color(0x081234, 0.38))
    ctx.addPath(tilePath)
    ctx.setFillColor(color(0x1D4ED8))
    ctx.fillPath()
    ctx.restoreGState()

    // Main diagonal gradient (deep royal blue -> vivid azure).
    ctx.saveGState()
    ctx.addPath(tilePath)
    ctx.clip()
    let bg = gradient([
        (0.00, 0x1A2C86, 1.0),
        (0.40, 0x1D55D4, 1.0),
        (0.76, 0x1B95EF, 1.0),
        (1.00, 0x4FD6FF, 1.0),
    ])
    ctx.drawLinearGradient(
        bg,
        start: CGPoint(x: 140, y: 930),
        end: CGPoint(x: 910, y: 110),
        options: [.drawsBeforeStartLocation, .drawsAfterEndLocation]
    )

    // Luminous highlight in the top-left corner.
    let glow = gradient([(0.0, 0xFFFFFF, 0.30), (1.0, 0xFFFFFF, 0.0)])
    ctx.drawRadialGradient(
        glow,
        startCenter: CGPoint(x: 250, y: 190),
        startRadius: 0,
        endCenter: CGPoint(x: 250, y: 190),
        endRadius: 620,
        options: [.drawsAfterEndLocation]
    )

    // Deep shade tucked into the bottom-right corner.
    let shade = gradient([(0.0, 0x07154A, 0.46), (1.0, 0x07154A, 0.0)])
    ctx.drawRadialGradient(
        shade,
        startCenter: CGPoint(x: 930, y: 920),
        startRadius: 0,
        endCenter: CGPoint(x: 930, y: 920),
        endRadius: 640,
        options: [.drawsAfterEndLocation]
    )
    ctx.restoreGState()

    // Inner rim highlight.
    ctx.saveGState()
    let rimRect = tile.insetBy(dx: 6, dy: 6)
    let rim = CGPath(roundedRect: rimRect, cornerWidth: tileRadius - 6, cornerHeight: tileRadius - 6, transform: nil)
    ctx.addPath(rim)
    ctx.setStrokeColor(color(0xFFFFFF, 0.34))
    ctx.setLineWidth(9)
    ctx.strokePath()
    ctx.restoreGState()

    // ---- Folder silhouette ----------------------------------------------
    let tab = CGRect(x: 238, y: 258, width: 256, height: 150)
    let body = CGRect(x: 238, y: 320, width: 548, height: 408)
    let folderPath = CGMutablePath()
    folderPath.addPath(CGPath(roundedRect: tab, cornerWidth: 42, cornerHeight: 42, transform: nil))
    folderPath.addPath(CGPath(roundedRect: body, cornerWidth: 60, cornerHeight: 60, transform: nil))

    // Shadow beneath the folder.
    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: -22), blur: 30, color: color(0x051033, 0.42))
    ctx.addPath(folderPath)
    ctx.setFillColor(color(0xFFFFFF))
    ctx.fillPath()
    ctx.restoreGState()

    // Folder fill: bright white with a cool blue tint towards the bottom.
    ctx.saveGState()
    ctx.addPath(folderPath)
    ctx.clip()
    let paper = gradient([
        (0.00, 0xFFFFFF, 1.0),
        (0.55, 0xF2F9FF, 1.0),
        (1.00, 0xC9E3FF, 1.0),
    ])
    ctx.drawLinearGradient(
        paper,
        start: CGPoint(x: 512, y: 250),
        end: CGPoint(x: 512, y: 750),
        options: [.drawsBeforeStartLocation, .drawsAfterEndLocation]
    )
    ctx.restoreGState()

    // ---- Bold "Z" cut-out -------------------------------------------------
    let zPath = CGMutablePath()
    zPath.move(to: CGPoint(x: 398, y: 462))
    zPath.addLine(to: CGPoint(x: 626, y: 462))
    zPath.addLine(to: CGPoint(x: 398, y: 618))
    zPath.addLine(to: CGPoint(x: 626, y: 618))

    ctx.saveGState()
    ctx.addPath(zPath)
    ctx.setLineWidth(72)
    ctx.setLineJoin(.miter)
    ctx.setMiterLimit(6)
    ctx.setLineCap(.butt)
    ctx.replacePathWithStrokedPath()
    ctx.clip()
    let zBlue = gradient([
        (0.00, 0x183FAF, 1.0),
        (0.50, 0x1A5FD8, 1.0),
        (1.00, 0x1A98EE, 1.0),
    ])
    ctx.drawLinearGradient(
        zBlue,
        start: CGPoint(x: 650, y: 440),
        end: CGPoint(x: 370, y: 650),
        options: [.drawsBeforeStartLocation, .drawsAfterEndLocation]
    )
    ctx.restoreGState()

    // ---- Zipper pull (amber accent) --------------------------------------
    // A small golden pull tab resting over the top-right corner of the Z,
    // hinting at the zipper in "zpX".
    ctx.saveGState()
    ctx.translateBy(x: 632, y: 452)
    ctx.rotate(by: -0.42)
    let pull = CGRect(x: -30, y: -58, width: 60, height: 112)
    let pullPath = CGPath(roundedRect: pull, cornerWidth: 26, cornerHeight: 26, transform: nil)
    ctx.addPath(pullPath)
    ctx.clip()
    let gold = gradient([
        (0.00, 0xFFEDB0, 1.0),
        (0.42, 0xFFC83A, 1.0),
        (1.00, 0xF28C00, 1.0),
    ])
    ctx.drawLinearGradient(
        gold,
        start: CGPoint(x: 0, y: -58),
        end: CGPoint(x: 0, y: 54),
        options: [.drawsBeforeStartLocation, .drawsAfterEndLocation]
    )
    ctx.restoreGState()

    ctx.saveGState()
    ctx.translateBy(x: 632, y: 452)
    ctx.rotate(by: -0.42)
    ctx.addPath(CGPath(roundedRect: CGRect(x: -30, y: -58, width: 60, height: 112), cornerWidth: 26, cornerHeight: 26, transform: nil))
    ctx.setStrokeColor(color(0x9A4A00, 0.45))
    ctx.setLineWidth(4)
    ctx.strokePath()
    // Hole in the pull tab.
    ctx.setFillColor(color(0x1B3E9E, 0.96))
    ctx.fillEllipse(in: CGRect(x: -11, y: -36, width: 22, height: 42))
    ctx.restoreGState()

    ctx.restoreGState()
}

func makeContext(_ size: Int) -> CGContext {
    let cs = CGColorSpaceCreateDeviceRGB()
    let ctx = CGContext(
        data: nil,
        width: size,
        height: size,
        bitsPerComponent: 8,
        bytesPerRow: size * 4,
        space: cs,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
    )!
    return ctx
}

func writePNG(_ image: CGImage, _ path: String) {
    let url = URL(fileURLWithPath: path) as CFURL
    guard let dest = CGImageDestinationCreateWithURL(url, UTType.png.identifier as CFString, 1, nil) else {
        fatalError("cannot create PNG destination: \(path)")
    }
    CGImageDestinationAddImage(dest, image, nil)
    if !CGImageDestinationFinalize(dest) {
        fatalError("cannot write PNG: \(path)")
    }
}

/// Writes straight-alpha RGBA bytes for ICO packing.
func writeRawRGBA(_ ctx: CGContext, _ size: Int, _ path: String) {
    guard let data = ctx.data else { fatalError("no bitmap data") }
    let ptr = data.bindMemory(to: UInt8.self, capacity: size * size * 4)
    var out = [UInt8](repeating: 0, count: size * size * 4)
    for i in 0..<(size * size * 4) {
        out[i] = ptr[i]
    }
    for p in stride(from: 0, to: out.count, by: 4) {
        let a = Int(out[p + 3])
        if a > 0 && a < 255 {
            out[p] = UInt8(min(255, (Int(out[p]) * 255 + a / 2) / a))
            out[p + 1] = UInt8(min(255, (Int(out[p + 1]) * 255 + a / 2) / a))
            out[p + 2] = UInt8(min(255, (Int(out[p + 2]) * 255 + a / 2) / a))
        }
    }
    try! Data(out).write(to: URL(fileURLWithPath: path))
}

// Render the full-size master and each required size.
let iconsetDir = outDir + "/AppIcon.iconset"
try? FileManager.default.removeItem(atPath: iconsetDir)
try FileManager.default.createDirectory(atPath: iconsetDir, withIntermediateDirectories: true)
try FileManager.default.createDirectory(atPath: outDir + "/raw", withIntermediateDirectories: true)

let iconsetEntries: [(String, Int)] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
    ("icon_512x512@2x.png", 1024),
]
for (name, size) in iconsetEntries {
    let ctx = makeContext(size)
    drawIcon(ctx, size)
    writePNG(ctx.makeImage()!, iconsetDir + "/" + name)
}

let icoSizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
for size in icoSizes {
    let ctx = makeContext(size)
    drawIcon(ctx, size)
    writeRawRGBA(ctx, size, outDir + "/raw/icon_\(size).rgba")
    if size == 256 {
        writePNG(ctx.makeImage()!, outDir + "/raw/icon_256.png")
    }
}

// Master preview.
let master = makeContext(512)
drawIcon(master, 512)
writePNG(master.makeImage()!, outDir + "/icon_preview_512.png")

print("rendered icon sizes in \(outDir)")
