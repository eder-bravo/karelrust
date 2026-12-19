// Compile with -D JOURNEY_TEST alongside Karel.swift and Practice.swift.
@main
struct JourneyTests {
    static func main() {
        let l = Lesson()
        func execute() {
            l.play()
            precondition(l.playing)
            while l.playing { l.advance() }
            precondition(l.ended)
        }
        let delivery: [Move] = [.forward, .pick, .left, .forward, .forward, .put]
        l.command(.pick)
        precondition(!l.message.isEmpty && l.moves.isEmpty)
        delivery.forEach(l.command)
        precondition(l.delivered && l.frame?.bag == 0)
        l.undo()
        precondition(l.frame?.bag == 1)
        l.command(.put)
        l.next()
        precondition(l.stage == .build)
        l.command(.forward)
        execute()
        precondition(!l.solved)
        delivery.dropFirst().forEach(l.command)
        execute()
        precondition(l.solved)
        l.next()
        l.choose(2)
        execute()
        precondition(l.solved)
        l.next()
        l.relocate(1)
        l.relocate(2)
        execute()
        precondition(l.run?.defect == nil)
        l.enter(.refute)
        l.relocate(5)
        l.relocate(1)
        execute()
        precondition(l.run?.defect != nil && l.frame?.bag == 1)
        l.explain(false)
        precondition(!l.solved)
        l.explain(true)
        l.next()
        precondition(l.stage == .repair && l.cells == Lesson.pair)
        for i in [0,2,1] {
            l.choose(i)
            execute()
            precondition(l.solved == (i == 1))
        }
        l.next()
        for rule in l.auditRules {
            precondition(l.stage == .audit)
            for i in 0..<3 {
                l.choose(i)
                execute()
                if i == 0 { l.judge(true); precondition(!l.solved) }
            }
            l.judge(rule == .skip)
            precondition(!l.solved)
            l.judge(rule == .all)
            precondition(l.solved)
            l.next()
        }
        precondition(l.completed.count == 6 && l.stage == .finish)
        print("Explora → Construye → Predice → Refuta → Repara → Audita × 2 → Fin OK")
    }
}
