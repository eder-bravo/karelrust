import uniffi.karel_ffi.*
import java.io.File

fun main() {
    val bytes = File("fuzz/seeds/xml/classic.mdo-kec").readBytes()
    val doc = openLegacy(bytes.copyOfRange(0, 48), bytes.copyOfRange(48, bytes.size))
    val pair = saveLegacy(doc)
    check(doc == openLegacy(pair.mdo, pair.kec))
    val p = "fixtures/competition/recursion."
    val xml = saveWorldXml(openWorldXml(File(p+"in").readText()))
    val src = File(p+"pas").readText()
    val expected = File(p+"out").readText()
    repeat(1000) { i ->
        KarelCode(src, SourceFormat.PASCAL).use { code ->
            check(code.matchesXml(xml, expected))
            code.debugXml(xml, 16u).use { d ->
                val first = d.advanceUpdate(1u)
                check(first.frames.size == 1 && first.retainedFrames == 0u)
                val back = d.rewindUpdate()
                check(back.steps == 1u && !back.canBack && back.retainedFrames == 0u)
                d.setHistoryByteLimit(512u)
                d.setBreakpoints(listOf(5u))
                d.runSteps(100u)
                check(d.pausedAtBreakpoint())
                d.setBreakpoints(emptyList())
                d.resume()
                check(d.historyBytes() in 1uL..512uL)
                val report = d.reportJson()
                check(report.contains("Finished"))
                if (i == 0) println(report)
            }
        }
    }
}
