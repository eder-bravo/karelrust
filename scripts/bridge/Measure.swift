import Foundation

// Host-only bridge comparison. Excludes compilation, rendering and playback delays.
@main enum Measure {
    @MainActor static func main() throws {
        let map = ChallengeMap.crossing
        let source = try ChallengePreset.crossing.program().source()
        let code = try KarelCode(source: source, format: .moduleJson)
        print("round,mode,steps,ns")
        for round in 1...9 {
            var reports: [String] = []
            for incremental in [round.isMultiple(of: 2), !round.isMultiple(of: 2)] {
                let debugger = try code.debugWorld(world: map.config, budgetJson: map.budgetJson, history: 512)
                var steps = 0
                var frame = map.initial
                var calls: [DebugCall] = []
                let start = DispatchTime.now().uptimeNanoseconds
                if incremental {
                    while true {
                        let update = try debugger.advanceUpdate(limit: 1)
                        if update.steps == 0 { break }
                        frame.apply(update)
                        calls.removeLast(calls.count - Int(update.retainedFrames))
                        calls += update.frames
                        steps += 1
                    }
                    precondition(frame.position == map.goal && calls.isEmpty)
                } else {
                    while try debugger.runSteps(limit: 1) > 0 {
                        _ = try debugger.reportJson()
                        _ = try debugger.stackJson(maxFrames: 256)
                        steps += 1
                    }
                }
                let elapsed = DispatchTime.now().uptimeNanoseconds - start
                reports.append(try debugger.reportJson())
                precondition(steps == 825)
                print("\(round),\(incremental ? "incremental" : "json"),\(steps),\(elapsed)")
            }
            precondition(reports[0] == reports[1])
        }
    }
}
