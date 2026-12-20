import Foundation
import Observation

enum Stage: String, CaseIterable {
    case practice = "Explora", build = "Construye", predict = "Predice", refute = "Refuta"
    case repair = "Repara", audit = "Audita", finish = "Recorrido completo"
}

enum Move: String, CaseIterable {
    case forward = "Move", left = "TurnLeft", pick = "PickBeeper", put = "PutBeeper"

    var title: String {
        switch self {
        case .forward: "Avanza"
        case .left: "Gira a la izquierda"
        case .pick: "Recoge"
        case .put: "Deja"
        }
    }
    var symbol: String {
        switch self {
        case .forward: "arrow.up"
        case .left: "arrow.turn.up.left"
        case .pick: "arrow.up.circle"
        case .put: "arrow.down.circle"
        }
    }
}

// Both direct manipulation and planned instructions use the same Rust VM.
enum Playground {
    static let start = FfiCoord(x: 2, y: 2), token = FfiCoord(x: 3, y: 2), goal = FfiCoord(x: 3, y: 4)
    static let squares = (1...5).flatMap { y in
        (1...7).map { x in FfiCoord(x: UInt32(x), y: UInt32(y)) }
    }.filter { $0 != goal } + [goal]

    static func count(_ b: FfiBeeperCount) -> UInt32 {
        if case .finite(let n) = b { return n }
        return 0
    }

    static func execute(_ moves: [Move]) throws -> (replay: FaroReplay, error: String?) {
        let world = FfiWorldConfig(width: 7, height: 5, karelPos: start, karelDir: .east,
                                   karelBag: .finite(count: 0),
                                   beepers: [FfiCellBeepers(coord: token, count: .finite(count: 1))], walls: [])
        let body = moves.map { "{\"\($0.rawValue)\":{}}" }.joined(separator: ",")
        let vm = try KarelSession(world: world, programJson: "{\"body\":[\(body)]}", limits: nil)
        func frame(_ label: String) -> FaroFrame {
            let state = vm.snapshot()
            let chips = Dictionary(uniqueKeysWithValues: state.beepers.map { ($0.coord, count($0.count)) })
            return FaroFrame(position: state.karelPos, heading: state.karelDir, bag: count(state.karelBag),
                             cells: squares.map { chips[$0] ?? 0 }, action: label)
        }
        var frames = [frame("Inicio")]
        var problem: String?
        for move in moves {
            let event = try vm.stepForward()
            if case .halted(.runtimeError(let error), _, _, _)? = event {
                switch error.kind {
                case .emptyBeeperBag: problem = "La mochila está vacía. Recoge el zumbador primero."
                case .emptyBeeperCell: problem = "Aquí no hay zumbador. Coloca a Karel encima de uno."
                default: problem = "Llegaste al borde. Gira para cambiar de dirección."
                }
            } else if case .action? = event {
                frames.append(frame(move.title))
                continue
            } else {
                throw KarelFfiError.InvalidChallenge
            }
            frames.append(frame(move.title))
            break
        }
        return (FaroReplay(width: 7, height: 5, path: squares, frames: frames, defect: nil,
                           minimal: false, inconclusive: false), problem)
    }

    static func guide(_ f: FaroFrame) -> (Move?, String) {
        if f.cells.last == 1 { return (nil, "¡Entregado! Sigue explorando o empieza el primer reto.") }
        let target = f.bag == 1 ? goal : squares[f.cells.firstIndex(of: 1) ?? 0]
        let p = f.position
        if p == target {
            return f.bag == 1 ? (.put, "Pulsa Deja para entregar el zumbador en la bandera.") :
                (.pick, "Ya estás encima. Pulsa Recoge y mira tu mochila.")
        }
        let aligned: Bool
        switch f.heading {
        case .east: aligned = p.x < target.x
        case .west: aligned = p.x > target.x
        case .north: aligned = p.y < target.y
        case .south: aligned = p.y > target.y
        }
        if !aligned { return (.left, "Pulsa Gira para dar un cuarto de vuelta a la izquierda.") }
        return (.forward, f.bag == 1 ? "Avanza hacia la bandera con el zumbador en tu mochila." :
            "Pulsa Avanza para llegar al zumbador amarillo.")
    }
}

@Observable final class Lesson {
    var stage: Stage = .practice
    var run: FaroReplay?
    var step = 0
    var playing = false
    var revision = UUID()
    var message = ""
    var moves: [Move] = []
    private(set) var selectedInstruction: Int?
    private var planReady = false
    var failure: String?
    var choice: Int?
    var source: Int?
    var moved = false
    var cells = Lesson.original
    var auditRules: [Rule] = [.skip, .all].shuffled()
    var auditIndex = 0
    var tests: [Int: Bool] = [:]
    var solved = false
    var completed: Set<Stage> = []

    static let original: [UInt32] = [0,1,0,0,0,1,0,0,0]
    static let pair: [UInt32] = [0,2,0,0,0,0,0,0,0]
    static let samples: [[UInt32]] = [original, pair, [0,1,0,0,0,0,0,0,1]]
    static let repairs: [Rule] = [.once, .all, .skip]
    var frame: FaroFrame? { run?.frames[step] }
    var ended: Bool { step > 0 && step == (run?.frames.count ?? 0) - 1 }
    var delivered: Bool { frame?.cells.last == 1 && failure == nil }
    var usedManual: Bool { stage == .practice || stage == .build }

    init() { enter(.practice) }

    func enter(_ next: Stage) {
        pause()
        stage = next
        moves = []
        selectedInstruction = nil
        planReady = false
        message = ""
        choice = nil
        source = nil
        moved = false
        solved = false
        failure = nil
        auditIndex = 0
        tests = [:]
        if stage == .audit { auditRules.shuffle() }
        switch next {
        case .practice, .build: manual()
        case .predict, .refute:
            cells = Self.original
            route(.once, cells)
        case .repair:
            if !cells.contains(2) { cells = Self.pair }
            route(.once, cells)
        case .audit: route(auditRules[0], Self.original)
        case .finish: break
        }
    }

    func manual() {
        pause()
        step = 0
        message = ""
        do {
            let result = try Playground.execute(moves)
            run = result.replay
            failure = result.error
            if stage == .practice {
                step = result.replay.frames.count - 1
                if let failure {
                    message = failure
                    moves.removeLast()
                }
            }
        } catch { run = nil; message = "No pude iniciar el tablero. Reinicia este paso." }
    }

    func command(_ m: Move) {
        guard usedManual, !playing else { return }
        if stage == .build, let index = selectedInstruction {
            moves[index] = m
            selectedInstruction = nil
            editPlan()
            return
        }
        guard moves.count < (stage == .practice ? 128 : 16) else {
            message = "Secuencia llena. Deshaz pasos o reinicia."
            return
        }
        moves.append(m)
        if stage == .practice { manual() }
        else { editPlan() }
    }

    func selectInstruction(_ index: Int) {
        guard stage == .build, !playing, moves.indices.contains(index) else { return }
        selectedInstruction = selectedInstruction == index ? nil : index
    }

    func removeInstruction() {
        guard stage == .build, !playing, let index = selectedInstruction else { return }
        moves.remove(at: index)
        selectedInstruction = nil
        editPlan()
    }

    private func editPlan() {
        planReady = false
        step = 0
        failure = nil
        message = ""
        solved = false
    }

    func undo() {
        guard usedManual, !playing, !moves.isEmpty else { return }
        moves.removeLast()
        selectedInstruction = nil
        if stage == .practice { manual() } else { editPlan() }
    }

    func route(_ rule: Rule, _ map: [UInt32]) {
        pause()
        step = 0
        message = ""
        do {
            let r = try routeReplay(rule: rule.rawValue, cells: map, large: false)
            guard !r.inconclusive else { throw KarelFfiError.InvalidChallenge }
            run = r
        } catch { run = nil; message = "No se pudo comprobar la ruta. Reinicia este paso." }
    }

    func relocate(_ index: Int) {
        guard stage == .refute, !playing, step == 0, !moved else { return }
        message = ""
        guard let from = source else {
            if cells[index] == 0 { message = "Elige primero un zumbador amarillo." }
            else { source = index }
            return
        }
        source = nil
        guard from != index else { return }
        cells[from] -= 1
        cells[index] += 1
        moved = true
        route(.once, cells)
    }

    func choose(_ index: Int) {
        choice = index
        message = ""
        switch stage {
        case .repair: route(Self.repairs[index], cells)
        case .audit: route(auditRules[auditIndex], Self.samples[index])
        default: break
        }
    }

    func pause() {
        playing = false
        revision = UUID()
    }

    func play() {
        if stage == .build {
            guard preparePlan() else { return }
            if ended { rewindPlan() }
            selectedInstruction = nil
        }
        guard let run, step + 1 < run.frames.count else { return }
        revision = UUID()
        playing = true
    }

    func advance() {
        guard playing else { return }
        showNextFrame()
    }

    func stepPlanForward() {
        guard stage == .build, !playing, preparePlan() else { return }
        selectedInstruction = nil
        showNextFrame()
    }

    func stepPlanBackward() {
        guard stage == .build, step > 0 else { return }
        pause()
        step -= 1
        solved = false
        message = ""
    }

    func rewindPlan() {
        guard stage == .build else { return }
        pause()
        step = 0
        solved = false
        message = ""
        selectedInstruction = nil
    }

    private func preparePlan() -> Bool {
        guard !moves.isEmpty else { return false }
        if !planReady {
            manual()
            planReady = run != nil
        }
        return planReady
    }

    private func showNextFrame() {
        guard let run, step+1 < run.frames.count else { pause(); return }
        step += 1
        guard ended else { return }
        pause()
        switch stage {
        case .build:
            solved = delivered
            message = failure.map { "Paso \(step). \($0)" } ?? (solved ? "¡Entrega completa!" : Playground.guide(run.frames[step]).1)
        case .predict:
            solved = choice == Int(run.frames[step].bag)
            message = solved ? "Recogió los dos. ¿Pasará lo mismo si los mueves?" :
                "Recogió \(run.frames[step].bag). Había uno en cada casilla ocupada."
        case .refute:
            if run.defect == nil { message = "Todavía recoge los dos. Prueba otra distribución." }
        case .repair:
            if run.defect != nil { message = "Todavía queda un zumbador. ¿Cómo repetirías la recogida?" }
            else if let choice {
                // A rule that succeeds here may still skip the goal.
                do {
                    let extra = try routeReplay(rule: Self.repairs[choice].rawValue, cells: Self.samples[2], large: false)
                    solved = !extra.inconclusive && extra.defect == nil
                    message = solved ? "Pasó tu mapa y otro con un zumbador en la meta." :
                        "Pasó tu mapa, pero al poner uno en la meta lo deja ahí."
                } catch { message = "No pude comprobar el segundo mapa. Vuelve a probar." }
            }
        case .audit:
            if let choice { tests[choice] = run.defect == nil }
        default: break
        }
    }

    func explain(_ correct: Bool) {
        solved = correct
        message = correct ? "Exacto. Con dos juntos, recoge uno y sigue de largo." :
            "Mira dónde quedó el zumbador y cuántas veces se detuvo a recoger."
    }

    func judge(_ passes: Bool) {
        guard !tests.isEmpty else { return }
        if passes && tests.values.contains(false) { message = "Hay una prueba con un zumbador pendiente. Revísala." }
        else if !passes && !tests.values.contains(false) { message = "Necesitas una prueba donde quede un zumbador." }
        else if passes && tests.count < Self.samples.count { message = "Prueba los tres mapas antes de aceptar la solución." }
        else {
            solved = true
            message = passes ? "Pasó los tres mapas. En otros mapas aún habría que comprobarlo." :
                "Encontraste el fallo. Karel se apaga antes de recoger en la meta."
        }
    }

    func restart() {
        completed = []
        enter(.practice)
    }

    func next() {
        guard solved || stage == .practice else { return }
        if stage == .audit && auditIndex == 0 {
            auditIndex = 1
            tests = [:]
            choice = nil
            solved = false
            route(auditRules[1], Self.original)
            return
        }
        if stage != .practice || delivered { completed.insert(stage) }
        if let next = Stage.allCases.drop(while: { $0 != stage }).dropFirst().first { enter(next) }
    }
}
