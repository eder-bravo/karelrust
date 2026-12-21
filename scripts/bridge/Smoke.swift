import Foundation

@main struct Smoke {
    static func main() throws {
        let bytes = try Data(contentsOf: URL(fileURLWithPath: "fuzz/seeds/xml/classic.mdo-kec"))
        let doc = try openLegacy(mdo: bytes.prefix(48), kec: bytes.dropFirst(48))
        let pair = try saveLegacy(file: doc)
        let again = try openLegacy(mdo: pair.mdo, kec: pair.kec)
        precondition(doc == again)
        let root = "fixtures/competition/recursion."
        let source = try String(contentsOfFile: root + "pas", encoding: .utf8)
        let expected = try String(contentsOfFile: root + "out", encoding: .utf8)
        let file = try openWorldXml(input: String(contentsOfFile: root + "in", encoding: .utf8))
        let xml = try saveWorldXml(file: file)
        for i in 0..<1000 {
            let c = try KarelCode(source: source, format: .pascal)
            let matched = try c.matchesXml(input: xml, expected: expected)
            precondition(matched)
            let d = try c.debugXml(input: xml, history: 16)
            let first = try d.advanceUpdate(limit: 1)
            precondition(first.frames.count == 1 && first.retainedFrames == 0)
            let back = try d.rewindUpdate()
            precondition(back.steps == 1 && !back.canBack && back.retainedFrames == 0)
            try d.setHistoryByteLimit(bytes: 512)
            try d.setBreakpoints(lines: [5])
            _ = try d.runSteps(limit: 100)
            let stopped = try d.pausedAtBreakpoint()
            precondition(stopped)
            try d.setBreakpoints(lines: [])
            try d.resume()
            let used = try d.historyBytes()
            let report = try d.reportJson()
            precondition(used > 0 && used <= 512 && report.contains("Finished"))
            if i == 0 { print(report) }
        }
    }
}
