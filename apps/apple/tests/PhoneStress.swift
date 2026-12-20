import Darwin
import Foundation
import SwiftUI
import UIKit

// Run as a separate, development-signed iPhone target with the Swift UniFFI
// bindings and the three recursion fixtures as bundle resources.
@main
struct PhoneStress: App {
    var body: some Scene {
        WindowGroup {
            Text("Prueba del motor de Karel")
                .task { @MainActor in
                    UIApplication.shared.isIdleTimerDisabled = true
                    let status = await Task.detached(priority: .userInitiated) {
                        runStressFromArguments()
                    }.value
                    UIApplication.shared.isIdleTimerDisabled = false
                    exit(status)
                }
        }
    }
}

private enum StressError: Error {
    case invalidCycleCount
    case missingFixture(String)
    case unexpectedResult(String)
    case memorySamplingFailed(kern_return_t)
}

private func fixture(_ ext: String) throws -> String {
    guard let url = Bundle.main.url(forResource: "recursion", withExtension: ext) else {
        throw StressError.missingFixture(ext)
    }
    return try String(contentsOf: url, encoding: .utf8)
}

private func exercise(source: String, input: String, expected: String) throws {
    let world = try openWorldXml(input: input)
    let xml = try saveWorldXml(file: world)
    let code = try KarelCode(source: source, format: .pascal)
    guard try code.matchesXml(input: xml, expected: expected) else {
        throw StressError.unexpectedResult("veredicto XML")
    }

    let debugger = try code.debugXml(input: xml, history: 16)
    try debugger.setHistoryByteLimit(bytes: 512)
    try debugger.setBreakpoints(lines: [5])
    _ = try debugger.runSteps(limit: 256)
    guard try debugger.pausedAtBreakpoint() else {
        throw StressError.unexpectedResult("punto de interrupción")
    }
    try debugger.setBreakpoints(lines: [])
    try debugger.resume()
    let finished = try debugger.reportJson()
    let bytes = try debugger.historyBytes()
    guard finished.contains("\"Finished\""), (1...512).contains(bytes) else {
        throw StressError.unexpectedResult("estado final o límite del historial")
    }
    guard try debugger.stepBackward(), try debugger.reportJson() != finished else {
        throw StressError.unexpectedResult("retroceso")
    }
    try debugger.reset()
    try debugger.resume()
    guard try debugger.reportJson() == finished else {
        throw StressError.unexpectedResult("ejecución tras reiniciar")
    }
}

private func runStressFromArguments() -> Int32 {
    do {
        let args = CommandLine.arguments
        var cycles = 500_000
        if let index = args.firstIndex(of: "--cycles") {
            guard args.indices.contains(index + 1),
                  let requested = Int(args[index + 1]),
                  requested >= 10_000, requested.isMultiple(of: 10_000) else {
                throw StressError.invalidCycleCount
            }
            cycles = requested
        }
        try runStress(cycles: cycles)
        return EXIT_SUCCESS
    } catch {
        print("FAIL \(error)")
        fflush(nil)
        return EXIT_FAILURE
    }
}

private func runStress(cycles: Int) throws {
    let source = try fixture("pas")
    let input = try fixture("in")
    let expected = try fixture("out")
    print("sample,cycles,elapsed_ms,resident_bytes,footprint_bytes")
    let start = DispatchTime.now().uptimeNanoseconds
    try sampleMemory(cycles: 0, start: start)
    for batch in 1...(cycles / 10_000) {
        for _ in 0..<10_000 {
            try autoreleasepool {
                try exercise(source: source, input: input, expected: expected)
            }
        }
        try sampleMemory(cycles: batch * 10_000, start: start)
    }
    print("PASS \(cycles) ciclos por Swift y UniFFI")
    fflush(nil)
}

private func sampleMemory(cycles: Int, start: UInt64) throws {
    var info = task_vm_info_data_t()
    var count = mach_msg_type_number_t(
        MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<integer_t>.size
    )
    let status = withUnsafeMutablePointer(to: &info) { pointer in
        pointer.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
            task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count)
        }
    }
    guard status == KERN_SUCCESS else {
        throw StressError.memorySamplingFailed(status)
    }
    let elapsed = (DispatchTime.now().uptimeNanoseconds - start) / 1_000_000
    print("sample,\(cycles),\(elapsed),\(info.resident_size),\(info.phys_footprint)")
    fflush(nil)
}
