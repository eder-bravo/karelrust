#if os(iOS) || JOURNEY_TEST
import Foundation
import Observation

enum ChallengeValue: String, CaseIterable {
    case void = "Void", number = "Int", condition = "Bool"

    var title: String {
        switch self {
        case .void: "Instrucción"
        case .number: "Número"
        case .condition: "Condición"
        }
    }

    var initial: ChallengeExpression {
        self == .condition ? .name("frontIsClear") : .number(1)
    }
}

struct ChallengeOperator: Identifiable {
    let id: String
    let title: String
    let output: ChallengeValue
    let inputs: [ChallengeValue]

    init(_ id: String, _ title: String, _ output: ChallengeValue, _ inputs: [ChallengeValue] = []) {
        self.id = id
        self.title = title
        self.output = output
        self.inputs = inputs
    }

    static let all: [Self] = [
        .init("frontIsClear", "Frente libre", .condition),
        .init("frontIsBlocked", "Frente bloqueado", .condition),
        .init("leftIsClear", "Izquierda libre", .condition),
        .init("leftIsBlocked", "Izquierda bloqueada", .condition),
        .init("rightIsClear", "Derecha libre", .condition),
        .init("rightIsBlocked", "Derecha bloqueada", .condition),
        .init("nextToABeeper", "Hay un zumbador", .condition),
        .init("notNextToABeeper", "No hay zumbador", .condition),
        .init("anyBeepersInBeeperBag", "Hay zumbadores en la mochila", .condition),
        .init("noBeepersInBeeperBag", "Mochila vacía", .condition),
        .init("facingNorth", "Mira al norte", .condition),
        .init("facingEast", "Mira al este", .condition),
        .init("facingSouth", "Mira al sur", .condition),
        .init("facingWest", "Mira al oeste", .condition),
        .init("notFacingNorth", "No mira al norte", .condition),
        .init("notFacingEast", "No mira al este", .condition),
        .init("notFacingSouth", "No mira al sur", .condition),
        .init("notFacingWest", "No mira al oeste", .condition),
        .init("true", "Verdadero", .condition),
        .init("false", "Falso", .condition),
        .init("beepersInBeeperBag", "Zumbadores en la mochila", .number),
        .init("beepersOnFloor", "Zumbadores en la casilla", .number),
        .init("currentColumn", "Columna actual", .number),
        .init("currentRow", "Fila actual", .number),
        .init("succ", "Sucesor", .number, [.number]),
        .init("pred", "Predecesor", .number, [.number]),
        .init("iszero", "Es cero", .condition, [.number]),
        .init("isinfinite", "Es infinito", .condition, [.number]),
        .init("!", "No", .condition, [.condition]),
        .init("&&", "Y", .condition, [.condition, .condition]),
        .init("||", "O", .condition, [.condition, .condition]),
        .init("==", "Igual a", .condition, [.number, .number]),
        .init("<", "Menor que", .condition, [.number, .number]),
        .init("<=", "Menor o igual a", .condition, [.number, .number])
    ]
}

indirect enum ChallengeExpression: Equatable {
    case number(Int)
    case name(String)
    case apply(String, [Self])

    init(moduleValue: Any) throws {
        guard let value = moduleValue as? [String: Any] else { throw ChallengeImportError.invalidModule }
        if let number = value["Number"] as? Int {
            self = .number(number)
        } else if let name = value["Name"] as? String {
            self = .name(name)
        } else if let call = value["Apply"] as? [Any], call.count == 2,
                  let name = call[0] as? String, let args = call[1] as? [Any] {
            self = .apply(name, try args.map(Self.init(moduleValue:)))
        } else {
            throw ChallengeImportError.invalidModule
        }
    }

    var json: [String: Any] {
        switch self {
        case .number(let value): ["Number": value]
        case .name(let name): ["Name": name]
        case .apply(let name, let args): ["Apply": [name, args.map(\.json)] as [Any]]
        }
    }

    var title: String {
        switch self {
        case .number(let number): return String(number)
        case .name(let name): return ChallengeOperator.all.first { $0.id == name }?.title ?? name
        case .apply(let name, let args):
            let label = ChallengeOperator.all.first { $0.id == name }?.title ?? name
            return "\(label)(\(args.map(\.title).joined(separator: ", ")))"
        }
    }
}

struct ChallengeCommand {
    enum Kind: Equatable {
        case move(Move), call, repeatLoop, condition, whileLoop, returnValue, halt, stopLoop, nextLoop, capture
    }

    var kind: Kind
    var expression: ChallengeExpression? = nil
    var otherwise = false

    var hasBody: Bool {
        switch kind {
        case .repeatLoop, .condition, .whileLoop: true
        default: false
        }
    }

    var configurable: Bool {
        if kind == .call, case .apply(_, let args)? = expression { return !args.isEmpty }
        return hasBody || expression != nil
    }

    var title: String {
        let value = expression?.title ?? ""
        switch kind {
        case .move(let move): return move.title
        case .call: return value
        case .repeatLoop: return "Repetir \(value) veces"
        case .condition: return "Si \(value.prefix(1).lowercased())\(value.dropFirst())"
        case .whileLoop: return "Mientras \(value.prefix(1).lowercased())\(value.dropFirst())"
        case .returnValue: return value.isEmpty ? "Regresa" : "Regresa \(value)"
        case .halt: return "Apágate"
        case .stopLoop: return "Rompe el ciclo"
        case .nextLoop: return "Siguiente vuelta"
        case .capture: return "Captura el estado"
        }
    }

    var symbol: String {
        switch kind {
        case .move(let move): move.symbol
        case .call: "arrow.turn.down.right"
        case .repeatLoop, .whileLoop: "repeat"
        case .condition: "arrow.triangle.branch"
        case .returnValue: "arrow.uturn.backward"
        case .halt: "stop"
        case .stopLoop: "arrow.turn.up.right"
        case .nextLoop: "forward.end"
        case .capture: "camera"
        }
    }

    static let repeatLoop = Self(kind: .repeatLoop, expression: .number(3))
    static let condition = Self(kind: .condition, expression: .name("nextToABeeper"))
    static let whileLoop = Self(kind: .whileLoop, expression: .name("frontIsClear"))
}

struct ChallengeRoutine: Identifiable {
    let id: UInt32
    let name: String
    let params: [String]
    let result: ChallengeValue

    var signature: String { "\(name)(\(params.joined(separator: ", ")))" }

    var call: ChallengeExpression {
        .apply(name, params.map { _ in .number(1) })
    }
}

struct ChallengeProgram {
    enum Block: Hashable {
        case routine(UInt32), body(UInt32), otherwise(UInt32)

        var owner: UInt32? {
            switch self {
            case .routine: nil
            case .body(let id), .otherwise(let id): id
            }
        }
    }

    struct Slot: Hashable {
        let block: Block
        let index: Int
    }

    struct Instruction: Identifiable {
        let id: UInt32
        var command: ChallengeCommand
    }

    var routines: [ChallengeRoutine] = []
    private(set) var blocks: [Block: [Instruction]] = [:]
    private var nextID: UInt32 = 1

    init() {}

    init(moduleJSON: String) throws {
        guard let module = try JSONSerialization.jsonObject(with: Data(moduleJSON.utf8)) as? [String: Any],
              let functions = module["functions"] as? [[String: Any]], let main = module["main"] else {
            throw ChallengeImportError.invalidModule
        }
        for function in functions {
            guard let name = function["name"] as? String, let params = function["params"] as? [String],
                  let result = (function["result"] as? String).flatMap(ChallengeValue.init(rawValue:)),
                  let body = function["body"] else { throw ChallengeImportError.invalidModule }
            let routine = ChallengeRoutine(id: nextID, name: name, params: params, result: result)
            nextID += 1
            routines.append(routine)
            try importBlock(body, into: .routine(routine.id))
        }
        try importBlock(main, into: .routine(0))
    }

    private mutating func importBlock(_ raw: Any, into block: Block) throws {
        guard let statements = raw as? [[String: Any]] else { throw ChallengeImportError.invalidModule }
        for entry in statements {
            if let kind = entry["kind"] as? String {
                switch kind {
                case "Break": _ = append(.init(kind: .stopLoop), to: block)
                case "Continue": _ = append(.init(kind: .nextLoop), to: block)
                default: throw ChallengeImportError.invalidModule
                }
                continue
            }
            guard let kind = entry["kind"] as? [String: Any], kind.count == 1,
                  let (name, value) = kind.first else { throw ChallengeImportError.invalidModule }
            switch name {
            case "Invoke":
                let expression = try ChallengeExpression(moduleValue: value)
                _ = append(Self.invocation(expression), to: block)
            case "Return":
                let expression = value is NSNull ? nil : try ChallengeExpression(moduleValue: value)
                _ = append(.init(kind: .returnValue, expression: expression), to: block)
            case "If", "IfEmptyElse", "While", "Repeat":
                guard let parts = value as? [Any], parts.count == (name == "If" ? 3 : 2) else {
                    throw ChallengeImportError.invalidModule
                }
                let kind: ChallengeCommand.Kind = switch name {
                case "While": .whileLoop
                case "Repeat": .repeatLoop
                default: .condition
                }
                let alternative = name == "If" ? parts[2] as? [[String: Any]] : nil
                let otherwise = name == "IfEmptyElse" || alternative?.isEmpty == false
                let row = append(.init(kind: kind, expression: try ChallengeExpression(moduleValue: parts[0]),
                                       otherwise: otherwise), to: block)
                try importBlock(parts[1], into: .body(row.id))
                if let alternative, otherwise { try importBlock(alternative, into: .otherwise(row.id)) }
            default:
                throw ChallengeImportError.invalidModule
            }
        }
    }

    private static func invocation(_ expression: ChallengeExpression) -> ChallengeCommand {
        let name: String
        switch expression {
        case .name(let value), .apply(let value, []): name = value
        default: return .init(kind: .call, expression: expression)
        }
        switch name {
        case "move": return .init(kind: .move(.forward))
        case "turnleft": return .init(kind: .move(.left))
        case "pickbeeper": return .init(kind: .move(.pick))
        case "putbeeper": return .init(kind: .move(.put))
        case "turnoff": return .init(kind: .halt)
        case "snapshot": return .init(kind: .capture)
        default: return .init(kind: .call, expression: .apply(name, []))
        }
    }

    func instructions(_ block: Block) -> [Instruction] { blocks[block, default: []] }

    func end(_ block: Block) -> Slot { Slot(block: block, index: instructions(block).count) }

    mutating func insert(_ command: ChallengeCommand, at slot: Slot) -> Instruction {
        let row = Instruction(id: nextID, command: command)
        nextID += 1
        blocks[slot.block, default: []].insert(row, at: slot.index)
        return row
    }

    mutating func append(_ command: ChallengeCommand, to block: Block) -> Instruction {
        insert(command, at: end(block))
    }

    mutating func change(_ id: UInt32, in block: Block, to command: ChallengeCommand) {
        guard let index = instructions(block).firstIndex(where: { $0.id == id }) else { return }
        blocks[block]?[index].command = command
    }

    mutating func remove(at slot: Slot) {
        let row = blocks[slot.block]?.remove(at: slot.index)
        guard let row else { return }
        for branch in [Block.body(row.id), .otherwise(row.id)] {
            while !instructions(branch).isEmpty { remove(at: Slot(block: branch, index: 0)) }
            blocks.removeValue(forKey: branch)
        }
    }

    mutating func addRoutine(name: String, parameters: Int, result: ChallengeValue) -> ChallengeRoutine {
        let params = (0..<parameters).map { $0 == 0 ? "n" : "n\($0 + 1)" }
        let routine = ChallengeRoutine(id: nextID, name: name, params: params, result: result)
        nextID += 1
        routines.append(routine)
        if result != .void {
            _ = append(ChallengeCommand(kind: .returnValue, expression: result.initial), to: .routine(routine.id))
        }
        return routine
    }

    func path(to id: UInt32, in block: Block) -> [Instruction]? {
        for row in instructions(block) {
            if row.id == id { return [row] }
            if row.command.hasBody, let path = path(to: id, in: .body(row.id)) {
                return [row] + path
            }
            if row.command.otherwise, let path = path(to: id, in: .otherwise(row.id)) {
                return [row] + path
            }
        }
        return nil
    }

    func source() throws -> String {
        func encode(_ block: Block) -> [[String: Any]] {
            instructions(block).map { row in
                let command = row.command
                let value = command.expression?.json ?? [:]
                let kind: Any
                switch command.kind {
                case .move(let move):
                    let name: String
                    switch move {
                    case .forward: name = "move"
                    case .left: name = "turnleft"
                    case .pick: name = "pickbeeper"
                    case .put: name = "putbeeper"
                    }
                    kind = ["Invoke": ChallengeExpression.name(name).json]
                case .call: kind = ["Invoke": value]
                case .halt: kind = ["Invoke": ChallengeExpression.name("turnoff").json]
                case .capture: kind = ["Invoke": ChallengeExpression.name("snapshot").json]
                case .repeatLoop: kind = ["Repeat": [value, encode(.body(row.id))] as [Any]]
                case .whileLoop: kind = ["While": [value, encode(.body(row.id))] as [Any]]
                case .condition:
                    let body = encode(.body(row.id))
                    let alternative = command.otherwise ? encode(.otherwise(row.id)) : []
                    if command.otherwise && alternative.isEmpty {
                        kind = ["IfEmptyElse": [value, body] as [Any]]
                    } else {
                        kind = ["If": [value, body, alternative] as [Any]]
                    }
                case .returnValue: kind = ["Return": command.expression?.json as Any? ?? NSNull()]
                case .stopLoop: kind = "Break"
                case .nextLoop: kind = "Continue"
                }
                return ["line": row.id, "kind": kind]
            }
        }

        let functions: [[String: Any]] = routines.map { routine in
            [
                "name": routine.name, "params": routine.params, "line": routine.id,
                "result": routine.result.rawValue, "body": encode(.routine(routine.id))
            ]
        }
        let module: [String: Any] = [
            "version": 1, "globals": true, "debug": true,
            "functions": functions, "main": encode(.routine(0))
        ]
        return String(decoding: try JSONSerialization.data(withJSONObject: module), as: UTF8.self)
    }

    static func route(east: Int, north: Int, collectOnNorthLeg: Bool) -> Self {
        var program = Self()
        let routine = program.addRoutine(name: "recogePasillo", parameters: 1, result: .void)
        let routineBlock = Block.routine(routine.id)
        let base = program.append(.init(kind: .condition, expression: .apply("iszero", [.name("n")])), to: routineBlock)
        _ = program.append(.init(kind: .returnValue), to: .body(base.id))
        _ = program.append(.init(kind: .move(.forward)), to: routineBlock)
        let check = program.append(.condition, to: routineBlock)
        _ = program.append(.init(kind: .move(.pick)), to: .body(check.id))
        _ = program.append(.init(kind: .call, expression: .apply(routine.name, [.apply("pred", [.name("n")])])), to: routineBlock)

        let main = Block.routine(0)
        _ = program.append(.init(kind: .call, expression: .apply(routine.name, [.number(east)])), to: main)
        _ = program.append(.init(kind: .move(.left)), to: main)
        if collectOnNorthLeg {
            _ = program.append(.init(kind: .call, expression: .apply(routine.name, [.number(north)])), to: main)
        } else {
            let walk = program.append(.init(kind: .repeatLoop, expression: .number(north)), to: main)
            _ = program.append(.init(kind: .move(.forward)), to: .body(walk.id))
        }
        let deliver = program.append(.init(kind: .whileLoop, expression: .name("anyBeepersInBeeperBag")), to: main)
        _ = program.append(.init(kind: .move(.put)), to: .body(deliver.id))
        _ = program.append(.init(kind: .halt), to: main)
        return program
    }
}

private enum ChallengeImportError: Error {
    case invalidModule
}

struct ChallengeFrame {
    var position: FfiCoord
    var direction: FfiDirection
    var beepers: [FfiCellBeepers]
    var bag: FfiBeeperCount

    var bagLabel: String {
        switch bag {
        case .finite(let count): String(count)
        case .infinite: "∞"
        }
    }

    mutating func apply(_ update: DebugUpdate) {
        position = update.position
        direction = update.direction
        bag = update.bag
        for cell in update.cells {
            let index = beepers.firstIndex { $0.coord == cell.coord }
            if case .finite(0) = cell.count {
                if let index { beepers.remove(at: index) }
            } else if let index {
                beepers[index] = cell
            } else {
                beepers.append(cell)
            }
        }
    }
}

struct ChallengeMap {
    let config: FfiWorldConfig
    // nil selects Rust's defaults. Imported challenges can carry the exact
    // budgetJson returned by openWorldXml, including per-action limits.
    var budgetJson: String? = nil
    let goal: FfiCoord
    let target: UInt32

    static let route: Self = {
        let row = (5...10).map { FfiWallEdge(coord: FfiCoord(x: $0, y: 3), side: .north) }
        let ceiling = (5...9).map { FfiWallEdge(coord: FfiCoord(x: $0, y: 4), side: .north) }
        let corners = (4...6).map { FfiWallEdge(coord: FfiCoord(x: 10, y: $0), side: .east) }
        let side = (5...6).map { FfiWallEdge(coord: FfiCoord(x: 9, y: $0), side: .east) }
        return Self(
            config: FfiWorldConfig(
                width: 15, height: 10, karelPos: FfiCoord(x: 5, y: 4), karelDir: .east,
                karelBag: .finite(count: 0),
                beepers: [6, 8, 10].map { FfiCellBeepers(coord: FfiCoord(x: $0, y: 4), count: .finite(count: 1)) },
                walls: row + ceiling + corners + side
            ),
            budgetJson: #"{"instructions":10000,"operations":200000,"depth":256,"arguments":32}"#,
            goal: FfiCoord(x: 10, y: 7), target: 3
        )
    }()

    static let crossing: Self = {
        let start = FfiCoord(x: 8, y: 12)
        let bend: UInt32 = 91
        let goal = FfiCoord(x: bend, y: 88)
        let southWall = (start.x...bend).map { FfiWallEdge(coord: FfiCoord(x: $0, y: start.y - 1), side: .north) }
        let northWall = (start.x..<bend).map { FfiWallEdge(coord: FfiCoord(x: $0, y: start.y), side: .north) }
        let eastWall = (start.y..<goal.y).map { FfiWallEdge(coord: FfiCoord(x: bend, y: $0), side: .east) }
        let westWall = ((start.y + 1)..<goal.y).map { FfiWallEdge(coord: FfiCoord(x: bend - 1, y: $0), side: .east) }
        let horizontal = [22, 54, bend].map { FfiCoord(x: $0, y: start.y) }
        let vertical = [37, 62, 80].map { FfiCoord(x: bend, y: $0) }
        let beepers = (horizontal + vertical).map { FfiCellBeepers(coord: $0, count: .finite(count: 1)) }
        return Self(
            config: FfiWorldConfig(
                width: 100, height: 100, karelPos: start, karelDir: .east, karelBag: .finite(count: 0),
                beepers: beepers, walls: southWall + northWall + eastWall + westWall
            ),
            budgetJson: #"{"arguments":32}"#,
            goal: goal, target: UInt32(beepers.count)
        )
    }()

    var initial: ChallengeFrame {
        ChallengeFrame(position: config.karelPos, direction: config.karelDir, beepers: config.beepers, bag: config.karelBag)
    }
}

enum ChallengePreset: String, CaseIterable {
    case route, crossing

    var title: String { self == .route ? "Ruta de recolección" : "Travesía 100 × 100" }
    var map: ChallengeMap { self == .route ? .route : .crossing }

    func program() -> ChallengeProgram {
        let world = map
        let start = world.config.karelPos
        return .route(east: Int(world.goal.x - start.x), north: Int(world.goal.y - start.y),
                      collectOnNorthLeg: self == .crossing)
    }
}

struct ChallengeVerdict: Equatable {
    enum Kind: Equatable { case accepted, wrongAnswer, runtimeError }
    let kind: Kind
    let badge: String
    let detail: String
}

extension DebugCall {
    var title: String {
        let arguments = zip(params, values).map { "\($0) = \($1)" }
        return "\(name)(\(arguments.joined(separator: ", ")))"
    }
}

@MainActor @Observable
final class ChallengeRun {
    let preset: ChallengePreset
    let map: ChallengeMap
    private(set) var program: ChallengeProgram
    private(set) var cursor = ChallengeProgram.Slot(block: .routine(0), index: 1)
    private(set) var routine: UInt32 = 0
    var playing = false
    private(set) var textSource: String?
    private(set) var sourceFormat: SourceFormat = .pascal
    private(set) var current: ChallengeFrame?
    private(set) var calls: [DebugCall] = []
    private(set) var active: UInt32?
    private(set) var faultCode: String?
    private(set) var error: String?
    private(set) var canBack = false
    private(set) var stopped = false
    private var debugger: KarelDebugger?
    private var insertionByRoutine: [UInt32: ChallengeProgram.Slot] = [:]
    private var sourceDraft: String?
    private var sourceChanged = false

    init(preset: ChallengePreset = .route) {
        self.preset = preset
        map = preset.map
        program = preset.program()
    }

    var frame: ChallengeFrame { current ?? map.initial }
    var canRestart: Bool { debugger != nil || error != nil }
    var delivered: UInt32 {
        guard case .finite(let count)? = frame.beepers.first(where: { $0.coord == map.goal })?.count else { return 0 }
        return count
    }
    var solved: Bool { stopped && error == nil && delivered == map.target && frame.bag == .finite(count: 0) }

    var verdict: ChallengeVerdict? {
        if let faultCode {
            return Self.verdict(forFault: faultCode, fallback: error)
        }
        if let error {
            return .init(kind: .runtimeError, badge: "NO - sintaxis", detail: "CE · \(error)")
        }
        if solved {
            return .init(
                kind: .accepted,
                badge: "SÍ",
                detail: "Aceptado (AC) · Entregaste los \(map.target) zumbadores en la meta."
            )
        }
        if stopped {
            let extra = frame.bag != .finite(count: 0) ? " Quedaron \(frame.bagLabel) en la mochila." : ""
            return .init(
                kind: .wrongAnswer,
                badge: "NO - incorrecto",
                detail: "Respuesta incorrecta (WA) · Llegaron \(delivered) de \(map.target) zumbadores a la meta.\(extra)"
            )
        }
        return nil
    }

    /// Active instruction ID inside the currently viewed routine: either the direct executing
    /// instruction or the innermost call-site row in this routine leading to the current frame.
    var activeRowInRoutine: UInt32? {
        if let active, program.path(to: active, in: .routine(routine)) != nil {
            return active
        }
        for call in calls.reversed() where call.line != 0 {
            if program.path(to: call.line, in: .routine(routine)) != nil {
                return call.line
            }
        }
        return nil
    }

    func selectRoutine(_ id: UInt32) {
        playing = false
        showRoutine(id)
    }

    func viewRoutine(_ id: UInt32) {
        showRoutine(id)
    }

    func selectSlot(_ slot: ChallengeProgram.Slot) {
        playing = false
        cursor = slot
    }

    private func showRoutine(_ id: UInt32) {
        guard routine != id else { return }
        insertionByRoutine[routine] = cursor
        routine = id
        cursor = insertionByRoutine[id] ?? program.end(.routine(id))
    }

    func insert(_ command: ChallengeCommand) {
        clearExecution()
        sourceDraft = nil
        let row = program.insert(command, at: cursor)
        if command.hasBody {
            cursor = .init(block: .body(row.id), index: 0)
        } else {
            cursor = .init(block: cursor.block, index: cursor.index + 1)
        }
    }

    func remove(at slot: ChallengeProgram.Slot) {
        clearExecution()
        sourceDraft = nil
        program.remove(at: slot)
        cursor = slot
    }

    func configure(_ row: UInt32, in block: ChallengeProgram.Block, as command: ChallengeCommand) {
        clearExecution()
        sourceDraft = nil
        program.change(row, in: block, to: command)
        let cursorInElse = cursor.block == .otherwise(row) || cursor.block.owner.map {
            program.path(to: $0, in: .otherwise(row)) != nil
        } == true
        if !command.otherwise && cursorInElse {
            cursor = program.end(.body(row))
        }
    }

    func addRoutine(name: String, parameters: Int, result: ChallengeValue) {
        clearExecution()
        sourceDraft = nil
        let created = program.addRoutine(name: name, parameters: parameters, result: result)
        showRoutine(created.id)
        cursor = .init(block: .routine(created.id), index: 0)
    }

    func updateSource(_ text: String) {
        guard textSource != text else { return }
        clearExecution()
        textSource = text
        sourceChanged = true
    }

    func resetProgram(restore: Bool) {
        clearExecution()
        textSource = nil
        sourceDraft = nil
        sourceChanged = false
        program = restore ? preset.program() : ChallengeProgram()
        insertionByRoutine.removeAll()
        routine = 0
        cursor = .init(block: .routine(0), index: restore ? 1 : 0)
    }

    func restart() {
        clearExecution()
    }

    private func clearExecution() {
        playing = false
        debugger = nil
        current = nil
        calls = []
        active = nil
        faultCode = nil
        error = nil
        stopped = false
        canBack = false
    }

    func openSource(_ format: SourceFormat) {
        do {
            let draft = textSource ?? sourceDraft
            if let draft, format == sourceFormat {
                clearExecution()
                textSource = draft
                return
            }
            let code = try KarelCode(source: draft ?? program.source(), format: draft == nil ? .moduleJson : sourceFormat)
            let rendered = try code.render(format: format)
            clearExecution()
            textSource = rendered
            sourceFormat = format
        } catch {
            self.error = diagnostic(error)
        }
    }

    func closeSource() {
        guard let source = textSource else { return }
        do {
            if sourceChanged {
                let code = try KarelCode(source: source, format: sourceFormat)
                program = try ChallengeProgram(moduleJSON: code.render(format: .moduleJson))
                insertionByRoutine.removeAll()
                routine = 0
                cursor = program.end(.routine(0))
            }
            sourceChanged = false
            sourceDraft = source
            textSource = nil
            clearExecution()
        } catch {
            playing = false
            self.error = diagnostic(error)
        }
    }

    func step(count: UInt32 = 1) {
        do {
            if debugger == nil {
                let code = try KarelCode(source: textSource ?? program.source(), format: textSource == nil ? .moduleJson : sourceFormat)
                debugger = try code.debugWorld(
                    world: map.config, budgetJson: map.budgetJson,
                    history: 512
                )
            }
            guard let debugger else { return }
            apply(try debugger.advanceUpdate(limit: count))
        } catch {
            self.error = diagnostic(error)
            playing = false
        }
    }

    func back() {
        playing = false
        do {
            guard let debugger else { return }
            apply(try debugger.rewindUpdate())
        } catch {
            self.error = diagnostic(error)
        }
    }

    private func apply(_ update: DebugUpdate) {
        if current == nil { current = map.initial }
        current?.apply(update)
        let removed = calls.count - Int(update.retainedFrames)
        if removed > 0 { calls.removeLast(removed) }
        if !update.frames.isEmpty { calls.append(contentsOf: update.frames) }
        stopped = update.finished
        faultCode = update.fault
        error = update.fault.map(Self.explain)
        canBack = update.canBack
        if stopped || update.paused { playing = false }
        active = update.line == 0 ? nil : update.line
    }

    private func diagnostic(_ error: Error) -> String {
        if case SourceError.Invalid(let detail) = error { return detail }
        return "No se pudo ejecutar el programa."
    }

    private static func verdict(forFault fault: String, fallback: String?) -> ChallengeVerdict {
        switch fault {
        case "BlockedByBorder", "BlockedByWall":
            return .init(kind: .runtimeError, badge: "NO - pared",
                         detail: "Error de ejecución (WALL) · Karel chocó con una pared.")
        case "EmptyBeeperCell":
            return .init(kind: .runtimeError, badge: "NO - sin zumbador",
                         detail: "Error de ejecución (WORLDUNDERFLOW) · No hay un zumbador en esta casilla.")
        case "EmptyBeeperBag":
            return .init(kind: .runtimeError, badge: "NO - mochila",
                         detail: "Error de ejecución (BAGUNDERFLOW) · La mochila está vacía.")
        case "Stack":
            return .init(kind: .runtimeError, badge: "NO - pila",
                         detail: "Error de ejecución (STACK) · Se alcanzó el límite de llamadas. Revisa el caso base.")
        case "Instructions", "Operations":
            return .init(kind: .runtimeError, badge: "NO - lento",
                         detail: "Límite de pasos (TLE) · Karel dio demasiados pasos. Revisa los ciclos.")
        case "Overflow", "Underflow":
            return .init(kind: .runtimeError, badge: "NO - rango",
                         detail: "Error de ejecución · El cálculo salió de rango.")
        default:
            return .init(kind: .runtimeError, badge: "NO - error",
                         detail: fallback ?? "El motor detuvo la ejecución (\(fault)).")
        }
    }

    private static func explain(_ fault: String) -> String {
        switch fault {
        case "BlockedByBorder", "BlockedByWall": return "Karel tiene una pared enfrente."
        case "EmptyBeeperCell": return "No hay un zumbador en esta casilla."
        case "EmptyBeeperBag": return "La mochila está vacía."
        case "Stack": return "Se alcanzó el límite de llamadas. Revisa el caso base."
        case "Instructions", "Operations": return "Se alcanzó el límite de pasos. Revisa los ciclos."
        case "Overflow", "Underflow": return "El cálculo produjo un valor fuera de rango."
        default: return "El motor detuvo la ejecución (\(fault))."
        }
    }
}

#endif
