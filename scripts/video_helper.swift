import Foundation
import AppKit
import AVFoundation
import CoreGraphics
import ImageIO
import UniformTypeIdentifiers

struct ProbeResult: Codable {
    let duration: Double
    let width: Int
    let height: Int
    let thumbnail: String
}

func fail(_ message: String) -> Never {
    FileHandle.standardError.write((message + "\n").data(using: .utf8)!)
    exit(1)
}

func number(_ value: String?) -> Double? {
    guard let value else { return nil }
    return Double(value)
}

var options: [String: String] = [:]
var index = 1
let arguments = CommandLine.arguments
while index < arguments.count {
    let key = arguments[index]
    guard key.hasPrefix("--"), index + 1 < arguments.count else {
        fail("Invalid arguments")
    }
    options[key] = arguments[index + 1]
    index += 2
}

let mode = options["--mode"] ?? "probe"
guard let input = options["--input"] else { fail("No input file was provided.") }
let inputURL = URL(fileURLWithPath: input)
guard FileManager.default.fileExists(atPath: inputURL.path) else { fail("\(inputURL.lastPathComponent) could not be found.") }

// MARK: Images and PDFs through ImageIO / CoreGraphics (no AVFoundation needed)

let maxImageSide = 32_000
let maxImagePixels = 80_000_000

func imageSource(_ url: URL) -> CGImageSource {
    guard let source = CGImageSourceCreateWithURL(url as CFURL, [kCGImageSourceShouldCache: false] as CFDictionary),
          CGImageSourceGetCount(source) > 0 else {
        fail("\(url.lastPathComponent) isn't an image this Mac can open.")
    }
    return source
}

/// Pixel size with EXIF orientation applied.
func orientedSize(_ source: CGImageSource) -> (Int, Int) {
    guard let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
          let width = properties[kCGImagePropertyPixelWidth] as? Int,
          let height = properties[kCGImagePropertyPixelHeight] as? Int,
          width > 0, height > 0 else {
        fail("The image data in \(inputURL.lastPathComponent) is damaged.")
    }
    let orientation = properties[kCGImagePropertyOrientation] as? Int ?? 1
    return orientation >= 5 ? (height, width) : (width, height)
}

func bitmapContext(width: Int, height: Int, opaque: Bool) -> CGContext {
    let alpha = opaque ? CGImageAlphaInfo.noneSkipLast : CGImageAlphaInfo.premultipliedLast
    guard let space = CGColorSpace(name: CGColorSpace.sRGB),
          let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0, space: space, bitmapInfo: alpha.rawValue) else {
        fail("There isn't enough memory to process this image.")
    }
    return context
}

func writeImage(_ image: CGImage, to path: String, type: String, label: String, properties: [CFString: Any] = [:]) {
    guard let destination = CGImageDestinationCreateWithURL(URL(fileURLWithPath: path) as CFURL, type as CFString, 1, nil) else {
        fail("This Mac can't write \(label) images.")
    }
    CGImageDestinationAddImage(destination, image, properties as CFDictionary)
    guard CGImageDestinationFinalize(destination) else { fail("The \(label) image couldn't be saved.") }
}

if mode == "image-info" {
    let (width, height) = orientedSize(imageSource(inputURL))
    print("{\"width\":\(width),\"height\":\(height)}")
    exit(0)
}

if mode == "image-decode" {
    guard let output = options["--output"] else { fail("No image destination was provided.") }
    let source = imageSource(inputURL)
    let (width, height) = orientedSize(source)
    guard width <= maxImageSide, height <= maxImageSide, width * height <= maxImagePixels else {
        fail("\(inputURL.lastPathComponent) is too large to process safely (\(width) × \(height)).")
    }
    let longest = max(width, height)
    let decodeOptions: [CFString: Any] = [
        kCGImageSourceCreateThumbnailFromImageAlways: true,
        kCGImageSourceCreateThumbnailWithTransform: true,
        kCGImageSourceThumbnailMaxPixelSize: min(longest, Int(options["--max-size"] ?? "") ?? longest),
        kCGImageSourceShouldCacheImmediately: true,
    ]
    guard let decoded = CGImageSourceCreateThumbnailAtIndex(source, 0, decodeOptions as CFDictionary) else {
        fail("The image data in \(inputURL.lastPathComponent) is damaged or incomplete.")
    }
    // Draw into sRGB so wide-gamut photos (iPhone Display P3) keep their colors once saved untagged.
    let context = bitmapContext(width: decoded.width, height: decoded.height, opaque: false)
    context.draw(decoded, in: CGRect(x: 0, y: 0, width: decoded.width, height: decoded.height))
    guard let image = context.makeImage() else { fail("The image couldn't be converted.") }
    writeImage(image, to: output, type: UTType.png.identifier, label: "PNG")
    exit(0)
}

if mode == "image-encode" {
    guard let output = options["--output"], let format = options["--format"] else { fail("No image destination was provided.") }
    let quality = min(max(number(options["--quality"]) ?? 82, 1), 100) / 100
    guard let image = CGImageSourceCreateImageAtIndex(imageSource(inputURL), 0, nil) else { fail("The converted image couldn't be read.") }
    switch format {
    case "heic":
        writeImage(image, to: output, type: "public.heic", label: "HEIC", properties: [kCGImageDestinationLossyCompressionQuality: quality])
    case "avif":
        writeImage(image, to: output, type: "public.avif", label: "AVIF", properties: [kCGImageDestinationLossyCompressionQuality: quality])
    case "tiff":
        // LZW keeps TIFFs lossless without the size of uncompressed data.
        writeImage(image, to: output, type: UTType.tiff.identifier, label: "TIFF", properties: [kCGImagePropertyTIFFDictionary: [kCGImagePropertyTIFFCompression: 5]])
    default:
        fail("Unsupported output format: \(format)")
    }
    exit(0)
}

if mode == "pdf-images" {
    guard let outputDir = options["--output-dir"], let pageList = options["--pages"] else { fail("No pages or destination were provided.") }
    let jpeg = options["--format"] == "jpg"
    let dpi = min(max(number(options["--dpi"]) ?? 150, 36), 600)
    guard let document = CGPDFDocument(inputURL as CFURL) else { fail("\(inputURL.lastPathComponent) couldn't be opened as a PDF.") }
    guard document.isUnlocked else { fail("\(inputURL.lastPathComponent) is password-protected. Unlock it first.") }
    let pages = pageList.split(separator: ",").compactMap { Int($0) }
    for (index, number) in pages.enumerated() {
        guard let page = document.page(at: number) else { fail("Page \(number) couldn't be read.") }
        let box = page.getBoxRect(.cropBox)
        let quarter = ((Int(page.rotationAngle) % 360) + 360) % 360
        let size = quarter == 90 || quarter == 270 ? CGSize(width: box.height, height: box.width) : box.size
        let scale = dpi / 72
        let width = Int((size.width * scale).rounded())
        let height = Int((size.height * scale).rounded())
        guard width > 0, height > 0, width <= maxImageSide, height <= maxImageSide, width * height <= maxImagePixels else {
            fail("Page \(number) is too large to render at \(Int(dpi)) dpi. Choose a lower resolution.")
        }
        let context = bitmapContext(width: width, height: height, opaque: true)
        context.setFillColor(CGColor(red: 1, green: 1, blue: 1, alpha: 1))
        context.fill(CGRect(x: 0, y: 0, width: width, height: height))
        context.scaleBy(x: scale, y: scale)
        context.concatenate(page.getDrawingTransform(.cropBox, rect: CGRect(origin: .zero, size: size), rotate: 0, preserveAspectRatio: true))
        context.drawPDFPage(page)
        guard let image = context.makeImage() else { fail("Page \(number) couldn't be rendered.") }
        let path = (outputDir as NSString).appendingPathComponent(String(format: "page-%05d.%@", number, jpeg ? "jpg" : "png"))
        if jpeg {
            writeImage(image, to: path, type: UTType.jpeg.identifier, label: "JPG", properties: [kCGImageDestinationLossyCompressionQuality: 0.9])
        } else {
            writeImage(image, to: path, type: UTType.png.identifier, label: "PNG")
        }
        print("PROGRESS \(index + 1)/\(pages.count)")
        fflush(stdout)
    }
    exit(0)
}

if mode == "doc-pdf" {
    // Lay out rich text (RTF/RTFD made by textutil) on the default paper size and save it as a PDF.
    guard let output = options["--output"] else { fail("No PDF destination was provided.") }
    guard let text = try? NSAttributedString(url: inputURL, options: [:], documentAttributes: nil) else {
        fail("\(inputURL.lastPathComponent) couldn't be read as a document.")
    }
    guard let info = NSPrintInfo.shared.copy() as? NSPrintInfo else { fail("Couldn't prepare the page layout.") }
    info.jobDisposition = .save
    info.dictionary()[NSPrintInfo.AttributeKey.jobSavingURL] = URL(fileURLWithPath: output)
    info.horizontalPagination = .fit
    info.verticalPagination = .automatic
    info.isVerticallyCentered = false
    info.isHorizontallyCentered = false
    for edge in [\NSPrintInfo.topMargin, \NSPrintInfo.bottomMargin, \NSPrintInfo.leftMargin, \NSPrintInfo.rightMargin] {
        info[keyPath: edge] = 54
    }
    let view = NSTextView(frame: NSRect(x: 0, y: 0, width: info.paperSize.width - 108, height: 10))
    view.textStorage?.setAttributedString(text)
    view.isVerticallyResizable = true
    if let container = view.textContainer {
        view.layoutManager?.ensureLayout(for: container)
    }
    view.sizeToFit()
    let operation = NSPrintOperation(view: view, printInfo: info)
    operation.showsPrintPanel = false
    operation.showsProgressPanel = false
    guard operation.run(), FileManager.default.fileExists(atPath: output) else { fail("The PDF couldn't be created.") }
    exit(0)
}

// MARK: Video through AVFoundation

let asset = AVURLAsset(url: inputURL, options: [AVURLAssetPreferPreciseDurationAndTimingKey: true])
let assetDuration = CMTimeGetSeconds(asset.duration)
guard assetDuration.isFinite, assetDuration > 0 else { fail("This video has no readable duration.") }
let tracks = asset.tracks(withMediaType: .video)
guard let track = tracks.first else { fail("This file doesn't contain a video track.") }
let transformed = track.naturalSize.applying(track.preferredTransform)
let videoWidth = max(1, Int(abs(transformed.width).rounded()))
let videoHeight = max(1, Int(abs(transformed.height).rounded()))

let generator = AVAssetImageGenerator(asset: asset)
generator.appliesPreferredTrackTransform = true
generator.requestedTimeToleranceBefore = .zero
generator.requestedTimeToleranceAfter = .zero

if mode == "probe" {
    guard let thumbnailPath = options["--thumbnail"] else { fail("No thumbnail destination was provided.") }
    generator.maximumSize = CGSize(width: 720, height: 720)
    let probeTime = CMTime(seconds: min(max(assetDuration * 0.18, 0.05), assetDuration - 0.05), preferredTimescale: 600)
    guard let image = try? generator.copyCGImage(at: probeTime, actualTime: nil) else {
        fail("The video preview couldn't be generated.")
    }
    let thumbnailURL = URL(fileURLWithPath: thumbnailPath) as CFURL
    guard let destination = CGImageDestinationCreateWithURL(thumbnailURL, UTType.jpeg.identifier as CFString, 1, nil) else {
        fail("Couldn't prepare the video preview.")
    }
    CGImageDestinationAddImage(destination, image, [kCGImageDestinationLossyCompressionQuality: 0.82] as CFDictionary)
    guard CGImageDestinationFinalize(destination) else { fail("Couldn't save the video preview.") }
    let result = ProbeResult(duration: assetDuration, width: videoWidth, height: videoHeight, thumbnail: thumbnailPath)
    let data = try JSONEncoder().encode(result)
    print(String(data: data, encoding: .utf8)!)
    exit(0)
}

guard mode == "gif" else { fail("Unknown video helper mode.") }
guard let output = options["--output"] else { fail("No GIF destination was provided.") }
let start = max(0, min(number(options["--start"]) ?? 0, assetDuration - 0.05))
let requestedDuration = number(options["--duration"]) ?? min(assetDuration - start, 6)
let duration = min(max(requestedDuration, 0.15), assetDuration - start)
let fps = min(max(number(options["--fps"]) ?? 12, 4), 20)
let width = min(max(Int(options["--width"] ?? "640") ?? 640, 160), 1280)
let loops = (options["--loop"] ?? "true") != "false"
let frameCount = min(300, max(1, Int((duration * fps).rounded())))
generator.maximumSize = CGSize(width: width, height: width * 4)

let outputURL = URL(fileURLWithPath: output)
try? FileManager.default.createDirectory(at: outputURL.deletingLastPathComponent(), withIntermediateDirectories: true)
try? FileManager.default.removeItem(at: outputURL)
guard let destination = CGImageDestinationCreateWithURL(outputURL as CFURL, UTType.gif.identifier as CFString, frameCount, nil) else {
    fail("Couldn't prepare the GIF file.")
}
let gifProperties: [CFString: Any] = [
    kCGImagePropertyGIFDictionary: [
        kCGImagePropertyGIFLoopCount: loops ? 0 : 1
    ]
]
CGImageDestinationSetProperties(destination, gifProperties as CFDictionary)
let frameDuration = 1.0 / fps
for frame in 0..<frameCount {
    let time = min(start + Double(frame) / fps, assetDuration - 0.01)
    let cmTime = CMTime(seconds: time, preferredTimescale: 600)
    guard let image = try? generator.copyCGImage(at: cmTime, actualTime: nil) else {
        fail("A frame at \(String(format: "%.2f", time))s could not be read.")
    }
    let frameProperties: [CFString: Any] = [
        kCGImagePropertyGIFDictionary: [
            kCGImagePropertyGIFDelayTime: frameDuration
        ]
    ]
    CGImageDestinationAddImage(destination, image, frameProperties as CFDictionary)
    print("PROGRESS \(frame + 1)/\(frameCount)")
    fflush(stdout)
}
guard CGImageDestinationFinalize(destination) else { fail("The GIF could not be finalized.") }
print("DONE")
