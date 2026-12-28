// Pictures -> a film (.mp4).   mp4 LIST.txt OUT.mp4      each line of the list: milliseconds, a space, the .png
import AVFoundation
import AppKit
let a = CommandLine.arguments, L = try! String(contentsOfFile: a[1], encoding: .utf8).split(separator: "\n").map { l in let p = l.split(separator: " ", maxSplits: 1); return (Int64(p[0])!, String(p[1])) }
func picture(_ f: String) -> CGImage { NSBitmapImageRep(data: try! Data(contentsOf: URL(fileURLWithPath: f)))!.cgImage! }
let one = picture(L[0].1), w = one.width / 2 * 2, h = one.height / 2 * 2, out = URL(fileURLWithPath: a[2]); try? FileManager.default.removeItem(at: out)
let writer = try! AVAssetWriter(outputURL: out, fileType: .mp4), input = AVAssetWriterInput(mediaType: .video, outputSettings: [AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: w, AVVideoHeightKey: h, AVVideoCompressionPropertiesKey: [AVVideoAverageBitRateKey: 4_000_000]])
let pool = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: input, sourcePixelBufferAttributes: [kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA, kCVPixelBufferWidthKey as String: w, kCVPixelBufferHeightKey as String: h])
input.expectsMediaDataInRealTime = false; writer.add(input); writer.startWriting(); writer.startSession(atSourceTime: .zero)
func add(_ i: CGImage, _ ms: Int64) {
  var b: CVPixelBuffer?; CVPixelBufferPoolCreatePixelBuffer(nil, pool.pixelBufferPool!, &b); let p = b!; CVPixelBufferLockBaseAddress(p, [])
  let c = CGContext(data: CVPixelBufferGetBaseAddress(p), width: w, height: h, bitsPerComponent: 8, bytesPerRow: CVPixelBufferGetBytesPerRow(p), space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)!
  c.draw(i, in: CGRect(x: 0, y: 0, width: w, height: h)); CVPixelBufferUnlockBaseAddress(p, []); while !input.isReadyForMoreMediaData { usleep(2000) }; pool.append(p, withPresentationTime: CMTime(value: ms, timescale: 1000))
}
var at: Int64 = 0; for (ms, f) in L { let i = picture(f); var t: Int64 = 0; while t < ms { add(i, at + t); t += 200 }; at += ms } // a picture that stands is written again five times a second: some players need it
input.markAsFinished(); writer.endSession(atSourceTime: CMTime(value: at, timescale: 1000)); let done = DispatchSemaphore(value: 0); writer.finishWriting { done.signal() }; done.wait()
print(a[2].split(separator: "/").last!, writer.status == .completed ? "\(Double((try! Data(contentsOf: out)).count) / 1e6) MB, \(Double(at) / 1000) s, \(w) x \(h)" : "FAILED \(String(describing: writer.error))"); exit(writer.status == .completed ? 0 : 1)
