// Compile with -D JOURNEY_TEST alongside Karel.swift, Practice.swift and ChallengeProgram.swift.
@main
struct JourneyTests {
    @MainActor static func main() throws {
        for preset in ChallengePreset.allCases {
            for batch: UInt32 in [1, 4, 100] {
                let run = ChallengeRun(preset: preset)
                for _ in 0..<2_000 where !run.stopped && run.error == nil {
                    run.step(count: batch)
                }
                precondition(run.solved && run.calls.isEmpty && run.frame.position == run.map.goal)
                run.back()
                precondition(!run.stopped)
                run.step()
                precondition(run.solved)
                run.restart()
                precondition(run.frame.position == run.map.initial.position && run.delivered == 0)
            }
        }
        var frame = ChallengeMap.route.initial
        var world = ChallengeMap.route.config
        world.karelBag = .infinite
        world.beepers = [FfiCellBeepers(coord: world.karelPos, count: .infinite)]
        let code = try KarelCode(source: "class program {program(){pickbeeper();turnoff();}}", format: .java)
        let debugger = try code.debugWorld(world: world, budgetJson: nil, history: 10)
        frame.apply(try debugger.advanceUpdate(limit: 1))
        precondition(frame.bag == .infinite && frame.bagLabel == "∞")
        precondition(frame.beepers.contains { $0.coord == world.karelPos && $0.count == .infinite })
        print("Retos, retroceso e infinito OK")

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
        l.stepPlanForward()
        l.selectInstruction(0)
        l.removeInstruction()
        l.play()
        l.stepPlanForward()
        precondition(!l.playing && l.step == 0 && l.moves.isEmpty)
        [.forward, .put, .left, .forward, .forward, .put].forEach(l.command)
        l.stepPlanForward()
        precondition(l.frame?.position == Playground.token && l.step == 1)
        l.stepPlanForward()
        precondition(l.ended && l.failure != nil && !l.solved)
        l.stepPlanBackward()
        precondition(!l.ended && l.step == 1 && l.message.isEmpty)
        l.selectInstruction(1)
        l.command(.pick)
        precondition(l.moves == delivery && l.step == 0 && l.frame?.position == Playground.start)
        precondition(!l.solved)
        l.command(.left)
        l.selectInstruction(6)
        l.removeInstruction()
        precondition(l.moves == delivery)
        l.stepPlanForward()
        l.stepPlanForward()
        precondition(l.frame?.bag == 1)
        l.rewindPlan()
        precondition(l.step == 0 && l.frame?.bag == 0 && l.moves == delivery)
        execute()
        precondition(l.solved)
        l.stepPlanBackward()
        precondition(!l.solved && l.frame?.bag == 1)
        l.stepPlanForward()
        precondition(l.solved && l.frame?.bag == 0)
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
