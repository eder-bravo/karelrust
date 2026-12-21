#if os(iOS)
import SwiftUI

struct FirstChallenge: View {
    private enum Panel: Identifiable {
        case palette, calls, configure(ChallengeProgram.Instruction, ChallengeProgram.Block)
        var id: String {
            switch self {
            case .palette: "palette"
            case .calls: "calls"
            case .configure(let row, _): "row-\(row.id)"
            }
        }
    }

    private enum EditorRow: Identifiable {
        case instruction(ChallengeProgram.Instruction, ChallengeProgram.Slot, Int, Int)
        case insert(ChallengeProgram.Slot, Int)
        case alternative(UInt32, Int, Int)
        case end(UInt32, Int)

        var id: String {
            switch self {
            case .instruction(let row, _, _, _): "row-\(row.id)"
            case .insert(let slot, _): "insert-\(slot.block)-\(slot.index)"
            case .alternative(let row, _, _): "else-\(row)"
            case .end(let row, _): "end-\(row)"
            }
        }
    }

    @State private var route = ChallengeRun()
    @State private var crossing = ChallengeRun(preset: .crossing)
    @State private var preset: ChallengePreset = CommandLine.arguments.contains("--map-100") ? .crossing : .route
    @State private var panel: Panel?
    @State private var resetDialog = false
    @State private var showVerdictDetail = false
    @State private var navStack: [UInt32] = []
    @State private var followKarel = false
    @State private var zoomLevel: Int?
    @State private var pinchStartZoom: Int?
    @State private var manualFocus: CGPoint?
    @State private var followingFocus: CGPoint?
    @State private var dragOrigin: CGPoint?
    @State private var codeExpanded = false
    @State private var visibleCodeRow: String?
    @State private var splitCodeRow: String?
    @State private var splitRoutine: UInt32 = 0
    @State private var splitCursor: ChallengeProgram.Slot?
    @State private var splitActive: UInt32?
    @AppStorage("karelPlaybackSpeed") private var playbackSpeed = PlaybackSpeed.normal
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    private var run: ChallengeRun { preset == .route ? route : crossing }
    private var currentRoutine: ChallengeRoutine? { run.program.routines.first { $0.id == run.routine } }
    private var selectedBlock: UInt32? { run.cursor.block.owner }
    private var scales: [BoardScale] {
        let nearby = BoardScale(columns: 9, rows: 6)
        let all = BoardScale(columns: Int(run.map.config.width), rows: Int(run.map.config.height))
        if preset == .route { return [nearby, .init(columns: 12, rows: 8), all] }
        return [
            nearby, .init(columns: 18, rows: 12), .init(columns: 30, rows: 20),
            .init(columns: 48, rows: 32), .init(columns: 75, rows: 50), all
        ]
    }
    private var zoomIndex: Int { zoomLevel ?? (preset == .crossing ? scales.count - 1 : 0) }
    private var viewport: BoardViewport {
        let robot = BoardViewport.worldPoint(run.frame.position)
        let goal = BoardViewport.worldPoint(run.map.goal)
        if followKarel {
            return .init(map: run.map, scale: scales[zoomIndex], focus: robot, following: nil)
        }
        let initialFocus = preset == .route ? CGPoint(x: (robot.x + goal.x) / 2, y: (robot.y + goal.y) / 2) : robot
        let focus = manualFocus ?? followingFocus ?? initialFocus
        return .init(map: run.map, scale: scales[zoomIndex], focus: focus, following: manualFocus == nil ? robot : nil)
    }
    private var insideLoop: Bool {
        guard let owner = run.cursor.block.owner,
              let ancestors = run.program.path(to: owner, in: .routine(run.routine)) else { return false }
        return ancestors.contains { $0.command.kind == .repeatLoop || $0.command.kind == .whileLoop }
    }

    var body: some View {
        GeometryReader { geometry in
            VStack(spacing: 0) {
                if !codeExpanded {
                    VStack(spacing: 0) {
                        header
                        board(available: geometry.size)
                        playbackBar
                    }
                    .frame(maxWidth: 560).frame(maxWidth: .infinity)
                    .transition(.offset(y: -20).combined(with: .opacity))
                }
                editor
                    .frame(maxWidth: 560).frame(maxWidth: .infinity)
                instructionBar
                    .frame(maxWidth: 560).frame(maxWidth: .infinity)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .foregroundStyle(ChallengePalette.ink)
        .background(ChallengePalette.surface.ignoresSafeArea())
        .preferredColorScheme(.light)
        .tint(.brand)
        .buttonStyle(.plain)
        .onChange(of: run.frame.position) { _, _ in
            if !followKarel && manualFocus == nil { followingFocus = viewport.center }
        }
        .onChange(of: run.routine) { _, id in
            if id == 0 { navStack = [] }
        }
        .onChange(of: run.verdict) { _, verdict in
            if verdict == nil { showVerdictDetail = false }
        }
        .task(id: run.playing ? playbackSpeed : nil) {
            let session = run
            let cadence = playbackSpeed.cadence(baseSteps: session.preset == .crossing ? 4 : 1)
            while session.playing {
                do { try await Task.sleep(for: cadence.delay) } catch { return }
                guard !Task.isCancelled, session.playing else { return }
                session.step(count: cadence.steps)
            }
        }
        .sheet(item: $panel, content: sheet)
        .confirmationDialog("¿Qué programa quieres abrir?", isPresented: $resetDialog, titleVisibility: .visible) {
            Button("Restaurar ejemplo", role: .destructive) {
                navStack = []
                run.resetProgram(restore: true)
            }
            Button("Empezar desde cero", role: .destructive) {
                navStack = []
                run.resetProgram(restore: false)
            }
            Button("Cancelar", role: .cancel) {}
        }
    }

    // MARK: - Header

    private var header: some View {
        let goalComplete = run.delivered >= run.map.target
        return HStack(spacing: 10) {
            Menu {
                ForEach(ChallengePreset.allCases, id: \.self) { option in
                    Button {
                        openPreset(option)
                    } label: {
                        Label(option.title, systemImage: option == preset ? "checkmark" : "map")
                    }
                }
            } label: {
                HStack(spacing: 7) {
                    glyph("mark", 22).accessibilityHidden(true)
                    Text(preset.title)
                        .font(.system(.subheadline, weight: .semibold))
                        .lineLimit(1)
                        .minimumScaleFactor(0.85)
                        .accessibilityAddTraits(.isHeader)
                    Image(systemName: "chevron.down")
                        .font(.system(size: 10, weight: .bold))
                        .foregroundStyle(ChallengePalette.muted)
                }
                .frame(minHeight: 42)
                .contentShape(Rectangle())
            }
            .accessibilityLabel("Cambiar reto: \(preset.title)")

            Spacer(minLength: 4)

            HStack(spacing: 12) {
                HStack(spacing: 4) {
                    glyph("bag", 17)
                    Text("\(run.frame.bagLabel)").monospacedDigit()
                }
                .accessibilityElement(children: .ignore)
                .accessibilityLabel("Mochila").accessibilityValue("\(run.frame.bagLabel)")
                .accessibilityIdentifier("challenge-bag")

                HStack(spacing: 4) {
                    glyph("goal", 17)
                    Text("\(run.delivered)/\(run.map.target)")
                        .monospacedDigit()
                        .foregroundStyle(goalComplete ? ChallengePalette.runningInk : ChallengePalette.ink)
                }
                .accessibilityElement(children: .ignore)
                .accessibilityLabel("Zumbadores en la meta")
                .accessibilityValue("\(run.delivered) de \(run.map.target)")
                .accessibilityIdentifier("challenge-goal")
            }
            .font(.footnote.weight(.semibold))

            Menu {
                Section("Retos") {
                    ForEach(ChallengePreset.allCases, id: \.self) { option in
                        Button(option.title, systemImage: option == preset ? "checkmark" : "map") {
                            openPreset(option)
                        }
                    }
                }
                Section("Velocidad (\(playbackSpeed.label))") {
                    Picker("Velocidad", selection: $playbackSpeed) {
                        ForEach(PlaybackSpeed.allCases, id: \.self) { speed in
                            Text(speed.title).tag(speed)
                        }
                    }
                }
                Section("Mapa (\(viewport.columns)×\(viewport.rows))") {
                    Button("Acercar", systemImage: "plus.magnifyingglass") { stepZoom(decrease: false) }
                        .disabled(!scales.indices.contains(zoomIndex - 1))
                    Button("Alejar", systemImage: "minus.magnifyingglass") { stepZoom(decrease: true) }
                        .disabled(!scales.indices.contains(zoomIndex + 1))
                    if !followKarel {
                        Button("Seguir a Karel", systemImage: "location.fill") { lockOnKarel() }
                    } else {
                        Button("Dejar de seguir a Karel", systemImage: "location.slash") { toggleFollowKarel() }
                    }
                }
                Section("Programa") {
                    Button("Insertar al inicio", systemImage: "text.insert") {
                        run.selectSlot(.init(block: .routine(run.routine), index: 0))
                    }
                    Button("Cambiar programa", systemImage: "arrow.counterclockwise") {
                        run.playing = false
                        resetDialog = true
                    }
                }
            } label: {
                Image(systemName: "ellipsis")
                    .font(.system(size: 18, weight: .medium))
                    .foregroundStyle(ChallengePalette.muted)
                    .frame(width: 40, height: 42)
                    .contentShape(Rectangle())
            }
            .accessibilityLabel("Opciones del reto")
        }
        .padding(.leading, 16).padding(.trailing, 8)
    }

    // MARK: - Hero Board

    private func boardDimensions(available: CGSize) -> CGSize {
        let width = min(available.width, 560)
        let aspect = CGFloat(viewport.rows) / CGFloat(viewport.columns)
        let height = min(width * aspect, available.height * 0.35)
        return CGSize(width: width, height: max(135, height))
    }

    private func board(available: CGSize) -> some View {
        let visible = viewport
        let size = boardDimensions(available: available)
        let focus = followKarel ? run.frame.position : visible.focusCell
        let isPanning = dragOrigin != nil
        return ChallengeBoard(map: run.map, frame: run.frame, viewport: visible)
            .frame(height: size.height)
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 5)
                .onChanged { drag in
                    guard zoomIndex < scales.count - 1, size.width > 0, size.height > 0 else { return }
                    followKarel = false
                    if dragOrigin == nil { dragOrigin = visible.center }
                    guard let origin = dragOrigin else { return }
                    let focus = CGPoint(
                        x: origin.x - drag.translation.width * CGFloat(visible.columns) / size.width,
                        y: origin.y + drag.translation.height * CGFloat(visible.rows) / size.height
                    )
                    manualFocus = BoardViewport(map: run.map, scale: scales[zoomIndex], focus: focus).center
                }
                .onEnded { _ in dragOrigin = nil })
            .simultaneousGesture(MagnifyGesture()
                .onChanged { value in
                    if pinchStartZoom == nil { pinchStartZoom = zoomIndex }
                    guard let start = pinchStartZoom else { return }
                    let delta = Int((-log2(max(0.25, value.magnification)) * 1.4).rounded())
                    let clamped = min(max(0, start + delta), scales.count - 1)
                    if clamped != zoomIndex {
                        if !followKarel && manualFocus == nil { followingFocus = visible.center }
                        zoomLevel = clamped
                    }
                }
                .onEnded { _ in pinchStartZoom = nil })
            .simultaneousGesture(SpatialTapGesture().onEnded { tap in
                guard preset == .crossing, zoomIndex == scales.count - 1, size.width > 0, size.height > 0 else { return }
                followKarel = false
                manualFocus = CGPoint(
                    x: visible.west + tap.location.x * CGFloat(visible.columns) / size.width,
                    y: visible.south + (size.height - tap.location.y) * CGFloat(visible.rows) / size.height
                )
                zoomLevel = 2
            })
            .overlay {
                if !followKarel {
                    boardCrosshair(active: isPanning)
                        .allowsHitTesting(false)
                        .accessibilityHidden(true)
                        .transition(.opacity)
                }
            }
            .overlay(alignment: .topLeading) {
                HStack(spacing: 6) {
                    Button(action: toggleFollowKarel) {
                        Image(systemName: followKarel ? "location.fill" : "location")
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(followKarel ? Color.brand : ChallengePalette.muted)
                            .frame(width: 32, height: 32)
                            .background {
                                if followKarel {
                                    Circle().fill(ChallengePalette.selection)
                                } else {
                                    Circle().fill(.ultraThinMaterial)
                                }
                            }
                            .overlay {
                                Circle().strokeBorder(
                                    followKarel ? Color.brand.opacity(0.45) : ChallengePalette.border.opacity(0.8),
                                    lineWidth: 1
                                )
                            }
                    }
                    .accessibilityLabel(followKarel ? "Dejar de seguir a Karel" : "Fijar y seguir a Karel")
                    .accessibilityValue(followKarel ? "Siguiendo" : "Libre")
                    .accessibilityIdentifier("challenge-center-robot")

                    Text("\(focus.x), \(focus.y)")
                        .font(.system(.caption2, design: .monospaced).weight(.semibold))
                        .monospacedDigit()
                        .foregroundStyle(isPanning || followKarel ? Color.brand : ChallengePalette.ink.opacity(0.82))
                        .padding(.horizontal, 9)
                        .frame(height: 28)
                        .background(.ultraThinMaterial, in: Capsule())
                        .overlay {
                            Capsule().strokeBorder(
                                isPanning || followKarel ? Color.brand.opacity(0.4) : ChallengePalette.border.opacity(0.75),
                                lineWidth: 1
                            )
                        }
                        .allowsHitTesting(false)
                        .accessibilityElement(children: .ignore)
                        .accessibilityLabel(followKarel ? "Posición de Karel: columna \(focus.x), fila \(focus.y)" : "Foco del mapa: columna \(focus.x), fila \(focus.y)")
                        .accessibilityIdentifier("challenge-focus-coord")
                }
                .padding(10)
            }
    }

    private func boardCrosshair(active: Bool) -> some View {
        let arm: CGFloat = 6.5
        let gap: CGFloat = 3.5
        let strokeColor = active ? Color.brand.opacity(0.8) : ChallengePalette.muted.opacity(0.55)
        let reticle = Path { path in
            let mid: CGFloat = 12
            path.move(to: CGPoint(x: mid - gap - arm, y: mid))
            path.addLine(to: CGPoint(x: mid - gap, y: mid))
            path.move(to: CGPoint(x: mid + gap, y: mid))
            path.addLine(to: CGPoint(x: mid + gap + arm, y: mid))
            path.move(to: CGPoint(x: mid, y: mid - gap - arm))
            path.addLine(to: CGPoint(x: mid, y: mid - gap))
            path.move(to: CGPoint(x: mid, y: mid + gap))
            path.addLine(to: CGPoint(x: mid, y: mid + gap + arm))
        }
        return ZStack {
            reticle.stroke(Color.white.opacity(0.78), style: StrokeStyle(lineWidth: 2.8, lineCap: .round))
            reticle.stroke(strokeColor, style: StrokeStyle(lineWidth: 1.35, lineCap: .round))
        }
        .frame(width: 24, height: 24)
    }

    // MARK: - Playback Bar (Directly Beneath the Board)

    private var playbackBar: some View {
        HStack(spacing: 4) {
            ghostTransport("arrow.counterclockwise", disabled: !run.canRestart) {
                run.restart()
            }
            .accessibilityLabel("Reiniciar ejecución")
            .accessibilityHint("Vuelve al mapa inicial y conserva el programa")
            .accessibilityIdentifier("challenge-restart")

            ghostTransport("backward.frame.fill", disabled: !run.canBack) { run.back() }
                .accessibilityLabel("Atrás")
                .accessibilityIdentifier("challenge-back")

            Button {
                if run.stopped {
                    run.restart()
                    run.step()
                    if run.error == nil && !run.stopped { run.playing = true }
                } else if run.playing {
                    run.playing = false
                } else {
                    run.step()
                    if run.error == nil && !run.stopped { run.playing = true }
                }
            } label: {
                Image(systemName: run.playing ? "pause.fill" : "play.fill")
                    .font(.system(size: 16, weight: .bold))
                    .frame(width: 48, height: 38)
                    .contentShape(Rectangle())
            }
            .buttonStyle(ChallengeKeyStyle(filled: true, tint: run.playing ? Color(0x4932AA) : ChallengePalette.play))
            .accessibilityLabel(primaryTitle)
            .accessibilityIdentifier("challenge-play")

            ghostTransport("forward.frame.fill", disabled: run.stopped) {
                run.playing = false
                run.step()
            }
            .accessibilityLabel("Paso")
            .accessibilityIdentifier("challenge-step")

            Spacer(minLength: 8)

            if let verdict = run.verdict {
                verdictPill(verdict)
                    .transition(.scale(scale: 0.92).combined(with: .opacity))
            } else {
                speedStepper
                    .transition(.opacity)
            }
        }
        .padding(.leading, 10).padding(.trailing, 14)
        .padding(.vertical, 7)
        .animation(reduceMotion ? nil : .easeOut(duration: 0.18), value: run.verdict)
        .background(ChallengePalette.paper)
        .overlay(alignment: .bottom) {
            Rectangle().fill(ChallengePalette.border.opacity(0.85)).frame(height: 1)
        }
    }

    private var speedStepper: some View {
        HStack(spacing: 0) {
            Button {
                if let slower = playbackSpeed.slower { playbackSpeed = slower }
            } label: {
                Image(systemName: "minus")
                    .font(.system(size: 12, weight: .bold))
                    .frame(width: 34, height: 36)
                    .contentShape(Rectangle())
            }
            .foregroundStyle(ChallengePalette.ink)
            .disabled(playbackSpeed.slower == nil)
            .opacity(playbackSpeed.slower == nil ? 0.3 : 1)
            .accessibilityLabel("Reducir velocidad")
            .accessibilityIdentifier("challenge-speed-down")

            Button {
                playbackSpeed = .normal
            } label: {
                Text(playbackSpeed.label)
                    .font(.system(.caption, design: .rounded).weight(.bold))
                    .monospacedDigit()
                    .foregroundStyle(playbackSpeed == .normal ? ChallengePalette.ink : Color.brand)
                    .frame(minWidth: 38, minHeight: 36)
                    .contentShape(Rectangle())
            }
            .accessibilityLabel("Velocidad \(playbackSpeed.label)")
            .accessibilityHint("Restablece la velocidad normal")
            .accessibilityIdentifier("challenge-speed")

            Button {
                if let faster = playbackSpeed.faster { playbackSpeed = faster }
            } label: {
                Image(systemName: "plus")
                    .font(.system(size: 12, weight: .bold))
                    .frame(width: 34, height: 36)
                    .contentShape(Rectangle())
            }
            .foregroundStyle(ChallengePalette.ink)
            .disabled(playbackSpeed.faster == nil)
            .opacity(playbackSpeed.faster == nil ? 0.3 : 1)
            .accessibilityLabel("Aumentar velocidad")
            .accessibilityIdentifier("challenge-speed-up")
        }
        .background(ChallengePalette.quiet, in: Capsule())
    }

    private var primaryTitle: String {
        if run.stopped { return "Ejecutar otra vez" }
        if run.playing { return "Pausar" }
        return run.canRestart ? "Continuar" : "Ejecutar"
    }

    private func ghostTransport(_ icon: String, disabled: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: icon)
                .font(.system(size: 15, weight: .semibold))
                .foregroundStyle(ChallengePalette.ink)
                .frame(width: 38, height: 40)
                .contentShape(Rectangle())
        }
        .disabled(disabled)
        .opacity(disabled ? 0.28 : 1)
    }

    private func verdictPill(_ verdict: ChallengeVerdict) -> some View {
        let isAccepted = verdict.kind == .accepted
        let bg = isAccepted ? ChallengePalette.running : Color(0xFFF0F3)
        let fg = isAccepted ? ChallengePalette.runningInk : Color.bad
        let icon = isAccepted ? "checkmark.circle.fill" : "xmark.circle.fill"
        return Button {
            showVerdictDetail.toggle()
        } label: {
            HStack(spacing: 5) {
                Image(systemName: icon)
                    .font(.system(size: 13, weight: .bold))
                Text(verdict.badge)
                    .font(.system(.caption, design: .rounded).weight(.bold))
                    .lineLimit(1)
                    .minimumScaleFactor(0.85)
            }
            .foregroundStyle(fg)
            .padding(.horizontal, 12)
            .frame(height: 36)
            .background(bg, in: Capsule())
            .overlay {
                Capsule().strokeBorder(fg.opacity(0.26), lineWidth: 1)
            }
        }
        .popover(isPresented: $showVerdictDetail, arrowEdge: .top) {
            Text(verdict.detail)
                .font(.footnote.weight(.medium))
                .foregroundStyle(ChallengePalette.ink)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: 260, alignment: .leading)
                .padding(.horizontal, 14)
                .padding(.vertical, 10)
                .presentationCompactAdaptation(.popover)
        }
        .accessibilityLabel(verdict.badge)
        .accessibilityValue(verdict.detail)
        .accessibilityHint("Toca para ver el detalle del veredicto")
        .accessibilityIdentifier("challenge-status")
    }

    private func stepZoom(decrease: Bool) {
        let target = zoomIndex + (decrease ? 1 : -1)
        guard scales.indices.contains(target) else { return }
        if !followKarel && manualFocus == nil { followingFocus = viewport.center }
        zoomLevel = target
    }

    private func lockOnKarel() {
        manualFocus = nil
        followingFocus = BoardViewport.worldPoint(run.frame.position)
        followKarel = true
    }

    private func toggleFollowKarel() {
        if followKarel {
            manualFocus = viewport.center
            followKarel = false
        } else {
            lockOnKarel()
        }
    }

    private func openPreset(_ value: ChallengePreset) {
        guard value != preset else { return }
        run.playing = false
        navStack = []
        followKarel = false
        zoomLevel = nil
        manualFocus = nil
        followingFocus = nil
        dragOrigin = nil
        visibleCodeRow = nil
        preset = value
    }

    private func routineName(_ id: UInt32) -> String {
        guard id != 0 else { return "Principal" }
        return run.program.routines.first { $0.id == id }?.signature ?? "Función"
    }

    private func targetRoutine(for command: ChallengeCommand) -> ChallengeRoutine? {
        guard command.kind == .call, let expression = command.expression else { return nil }
        let name: String
        switch expression {
        case .name(let value), .apply(let value, _): name = value
        case .number: return nil
        }
        return run.program.routines.first { $0.name == name }
    }

    private func drillInto(_ routine: ChallengeRoutine) {
        guard routine.id != run.routine else { return }
        if navStack.last != run.routine {
            navStack.append(run.routine)
        }
        withAnimation(reduceMotion ? nil : .easeInOut(duration: 0.18)) {
            run.viewRoutine(routine.id)
        }
    }

    private func navigateUp() {
        let destination = navStack.popLast() ?? 0
        withAnimation(reduceMotion ? nil : .easeInOut(duration: 0.18)) {
            run.viewRoutine(destination)
        }
    }

    private func navigateToTrail(index: Int) {
        guard navStack.indices.contains(index) else {
            navStack = []
            run.viewRoutine(0)
            return
        }
        let destination = navStack[index]
        navStack = Array(navStack.prefix(index))
        withAnimation(reduceMotion ? nil : .easeInOut(duration: 0.18)) {
            run.viewRoutine(destination)
        }
    }

    private var breadcrumbTrail: [UInt32] {
        if !navStack.isEmpty { return navStack }
        return run.routine == 0 ? [] : [0]
    }

    // MARK: - Blocks Editor

    private var editor: some View {
        VStack(spacing: 0) {
            if run.routine != 0 {
                HStack(spacing: 4) {
                    Button(action: navigateUp) {
                        Image(systemName: "chevron.left")
                            .font(.system(size: 13, weight: .bold))
                            .foregroundStyle(Color.brand)
                            .frame(width: 28, height: 36)
                            .contentShape(Rectangle())
                    }
                    .accessibilityLabel("Volver a \(routineName(breadcrumbTrail.last ?? 0))")

                    ScrollView(.horizontal) {
                        HStack(spacing: 5) {
                            ForEach(Array(breadcrumbTrail.enumerated()), id: \.offset) { index, ancestorID in
                                Button {
                                    navigateToTrail(index: index)
                                } label: {
                                    Text(routineName(ancestorID))
                                        .font(.system(.caption, design: ancestorID == 0 ? .default : .monospaced).weight(.medium))
                                        .foregroundStyle(ChallengePalette.muted)
                                        .lineLimit(1)
                                        .frame(minHeight: 36)
                                        .contentShape(Rectangle())
                                }
                                Image(systemName: "chevron.right")
                                    .font(.system(size: 9, weight: .bold))
                                    .foregroundStyle(ChallengePalette.muted.opacity(0.6))
                            }
                            Text(routineName(run.routine))
                                .font(.system(.footnote, design: .monospaced).weight(.semibold))
                                .foregroundStyle(ChallengePalette.ink)
                                .lineLimit(1)
                        }
                    }
                    .scrollIndicators(.hidden)
                }
                .padding(.leading, 8).padding(.trailing, 12)
                .background(ChallengePalette.surface)
                .overlay(alignment: .bottom) {
                    Rectangle().fill(ChallengePalette.border.opacity(0.75)).frame(height: 1)
                }
            }

            visualEditor
                .overlay(alignment: .bottomTrailing) {
                    HStack(spacing: 8) {
                        if !run.calls.isEmpty {
                            Button {
                                panel = .calls
                            } label: {
                                HStack(spacing: 4) {
                                    Image(systemName: "square.stack.3d.up.fill")
                                        .font(.system(size: 11, weight: .semibold))
                                    Text("\(run.calls.count)")
                                        .font(.system(.caption, design: .rounded).weight(.bold))
                                        .monospacedDigit()
                                }
                                .foregroundStyle(ChallengePalette.runningInk)
                                .padding(.horizontal, 10)
                                .frame(height: 34)
                                .background(ChallengePalette.running.opacity(0.95), in: Capsule())
                                .overlay {
                                    Capsule().strokeBorder(ChallengePalette.runningInk.opacity(0.24), lineWidth: 1)
                                }
                            }
                            .accessibilityLabel("Pila de llamadas: \(run.calls.count)")
                            .accessibilityIdentifier("challenge-stack")
                        }

                        Button(action: togglePerspective) {
                            Image(systemName: codeExpanded
                                  ? "arrow.down.right.and.arrow.up.left"
                                  : "arrow.up.left.and.arrow.down.right")
                                .font(.system(size: 12, weight: .semibold))
                                .foregroundStyle(codeExpanded ? Color.brand : ChallengePalette.muted)
                                .frame(width: 34, height: 34)
                                .background(.ultraThinMaterial, in: Circle())
                                .overlay {
                                    Circle().strokeBorder(
                                        codeExpanded ? Color.brand.opacity(0.4) : ChallengePalette.border.opacity(0.8),
                                        lineWidth: 1
                                    )
                                }
                        }
                        .accessibilityLabel(codeExpanded ? "Ver mapa" : "Ampliar código")
                        .accessibilityIdentifier("challenge-code-perspective")
                    }
                    .padding(12)
                }
        }
        .background(ChallengePalette.surface)
    }

    private func togglePerspective() {
        if !codeExpanded {
            splitCodeRow = visibleCodeRow
            splitRoutine = run.routine
            splitCursor = run.cursor
            splitActive = run.active
        }
        withAnimation(reduceMotion ? nil : .easeInOut(duration: 0.22)) {
            codeExpanded.toggle()
        }
        if !codeExpanded && splitRoutine == run.routine && splitCursor == run.cursor && splitActive == run.active {
            visibleCodeRow = splitCodeRow
        }
    }

    private var visualEditor: some View {
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(spacing: 2) {
                    ForEach(editorRows) { row in
                        switch row {
                        case .instruction(let instruction, let slot, let depth, let line):
                            instructionRow(instruction, slot: slot, depth: depth, line: line)
                        case .insert(let slot, let depth):
                            slotRow(slot, depth: depth)
                        case .alternative(let owner, let depth, let line):
                            alternativeRow(owner: owner, depth: depth, line: line)
                        case .end(_, let depth):
                            HStack(spacing: 0) {
                                gutter(nil, depth: max(0, depth - 1))
                                Spacer()
                            }
                            .frame(height: 4)
                            .accessibilityHidden(true)
                        }
                    }
                }
                .scrollTargetLayout()
                .padding(.horizontal, 12)
                .padding(.top, 10)
                .padding(.bottom, 52)
            }
            .scrollPosition(id: $visibleCodeRow)
            .onChange(of: run.activeRowInRoutine) { _, id in
                if let id { proxy.scrollTo("row-\(id)") }
            }
            .onChange(of: run.cursor) { _, cursor in
                if run.activeRowInRoutine == nil { proxy.scrollTo("insert-\(cursor.block)-\(cursor.index)") }
            }
        }
    }

    private var editorRows: [EditorRow] {
        var line = 0
        return rows(in: .routine(run.routine), depth: 0, line: &line)
    }

    private func rows(in block: ChallengeProgram.Block, depth: Int, line: inout Int) -> [EditorRow] {
        let instructions = run.program.instructions(block)
        var visible: [EditorRow] = []
        for index in 0...instructions.count {
            let slot = ChallengeProgram.Slot(block: block, index: index)
            if run.cursor == slot || instructions.isEmpty {
                visible.append(.insert(slot, depth))
            }
            guard index < instructions.count else { break }
            let child = instructions[index]
            line += 1
            visible.append(.instruction(child, slot, depth, line))
            if child.command.hasBody {
                visible += rows(in: .body(child.id), depth: depth + 1, line: &line)
                if child.command.otherwise {
                    line += 1
                    visible.append(.alternative(child.id, depth, line))
                    visible += rows(in: .otherwise(child.id), depth: depth + 1, line: &line)
                }
                visible.append(.end(child.id, depth + 1))
            }
        }
        return visible
    }

    private func gutter(_ number: Int?, depth: Int, highlighted: Bool = false) -> some View {
        HStack(spacing: 0) {
            Text(number.map(String.init) ?? "")
                .font(.system(.caption2, design: .monospaced)).monospacedDigit()
                .foregroundStyle(highlighted ? Color.brand : ChallengePalette.muted.opacity(0.6))
                .frame(width: 20, alignment: .trailing)
                .padding(.trailing, 10)
            ForEach(0..<min(depth, 4), id: \.self) { index in
                let activeGuide = highlighted && index == min(depth, 4) - 1
                Rectangle()
                    .fill(activeGuide ? Color.brand.opacity(0.85) : ChallengePalette.border)
                    .frame(width: activeGuide ? 1.8 : 1)
                    .frame(width: 14, alignment: .leading)
            }
        }
        .accessibilityHidden(true)
    }

    private func slotRow(_ slot: ChallengeProgram.Slot, depth: Int) -> some View {
        let empty = run.program.instructions(slot.block).isEmpty
        let selected = run.cursor == slot
        return Button {
            run.selectSlot(slot)
            panel = .palette
        } label: {
            HStack(spacing: 0) {
                gutter(nil, depth: depth, highlighted: selected)
                if empty {
                    Label("Agregar instrucción", systemImage: "plus")
                        .font(.system(.caption, design: .monospaced).weight(.medium))
                        .foregroundStyle(Color.brand)
                        .padding(.vertical, 8)
                } else {
                    HStack(spacing: 5) {
                        Circle()
                            .fill(Color.brand)
                            .frame(width: 5, height: 5)
                        Rectangle()
                            .fill(Color.brand.opacity(0.32))
                            .frame(height: 1.5)
                    }
                    .padding(.vertical, 3)
                }
                Spacer(minLength: 4)
            }
            .frame(maxWidth: .infinity, minHeight: empty ? 38 : 12, alignment: .leading)
            .contentShape(Rectangle())
        }
        .accessibilityLabel(empty ? "Agregar instrucción aquí" : insertionLabel(slot.block))
        .accessibilityIdentifier(selected ? "challenge-insert-current" : "challenge-insert-empty")
    }

    private func insertionLabel(_ block: ChallengeProgram.Block) -> String {
        switch block {
        case .routine: return "Insertar aquí"
        case .otherwise: return "Insertar en Sino"
        case .body(let owner):
            let kind = run.program.path(to: owner, in: .routine(run.routine))?.last?.command.kind
            switch kind {
            case .condition: return "Insertar en Si"
            case .repeatLoop: return "Insertar en Repetir"
            case .whileLoop: return "Insertar en Mientras"
            default: return "Insertar dentro"
            }
        }
    }

    private func alternativeRow(owner: UInt32, depth: Int, line: Int) -> some View {
        let selected = run.cursor.block == .otherwise(owner)
        return Button {
            run.selectSlot(.init(block: .otherwise(owner), index: 0))
        } label: {
            HStack(spacing: 0) {
                gutter(line, depth: depth, highlighted: selected)
                Text("sino")
                    .font(.system(.footnote, design: .monospaced).weight(.semibold))
                    .foregroundStyle(ChallengePalette.syntax)
                Spacer(minLength: 0)
            }
            .frame(minHeight: 36)
            .contentShape(Rectangle())
        }
        .background(selected ? ChallengePalette.selection.opacity(0.7) : Color.clear, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
        .accessibilityLabel("Sino")
        .accessibilityHint("Coloca la inserción dentro de esta rama")
    }

    private func instructionRow(_ row: ChallengeProgram.Instruction, slot: ChallengeProgram.Slot, depth: Int, line: Int) -> some View {
        let command = row.command
        let calledRoutine = targetRoutine(for: command)
        let canDrill = calledRoutine != nil && calledRoutine?.id != run.routine
        let active = run.activeRowInRoutine == row.id
        let after = ChallengeProgram.Slot(block: slot.block, index: slot.index + 1)
        let ownsSelection = row.id == selectedBlock
        let selected = run.cursor == after || ownsSelection
        let showsActions = run.cursor == after || (ownsSelection && run.cursor.index == 0)
        let inScope = selectedBlock != nil && slot.block.owner == selectedBlock
        let title = HStack(spacing: 0) {
            gutter(line, depth: depth, highlighted: selected || inScope)
            code(command)
                .font(.system(.footnote, design: .monospaced))
                .fixedSize(horizontal: false, vertical: true)
                .padding(.vertical, 8)
            Spacer(minLength: 4)
            if canDrill && !showsActions && !active {
                Image(systemName: "chevron.right")
                    .font(.system(size: 10, weight: .semibold))
                    .foregroundStyle(ChallengePalette.muted.opacity(0.45))
                    .padding(.trailing, 4)
                    .accessibilityHidden(true)
            }
            if active {
                Image(systemName: run.error == nil ? "play.fill" : "exclamationmark.circle.fill")
                    .font(.caption2)
                    .foregroundStyle(run.error == nil ? ChallengePalette.runningInk : Color.bad)
                    .padding(.trailing, showsActions ? 4 : 8)
                    .accessibilityHidden(true)
            }
        }
        .frame(minHeight: 36)
        .contentShape(Rectangle())

        return HStack(spacing: 0) {
            Group {
                if let calledRoutine, canDrill {
                    title.padding(.trailing, showsActions ? 0 : 8)
                        .contentShape(Rectangle())
                        .onTapGesture(count: 2) { drillInto(calledRoutine) }
                        .onTapGesture(count: 1) { run.selectSlot(after) }
                        .accessibilityElement(children: .ignore)
                        .accessibilityLabel(command.title)
                        .accessibilityHint("Toca para seleccionar o toca dos veces para abrir \(calledRoutine.name)")
                        .accessibilityAction(named: "Abrir función") { drillInto(calledRoutine) }
                } else {
                    Button {
                        run.selectSlot(after)
                    } label: {
                        title.padding(.trailing, showsActions ? 0 : 8).contentShape(Rectangle())
                    }
                    .accessibilityLabel(command.title)
                    .accessibilityHint("Coloca la inserción debajo")
                }
            }
            .accessibilityAddTraits(selected ? .isSelected : [])
            .accessibilityValue(active ? "En ejecución" : "")
            .contextMenu { instructionActions(row, slot: slot) }
            if showsActions {
                if command.hasBody {
                    Button {
                        run.selectSlot(.init(block: .body(row.id), index: 0))
                    } label: {
                        Image(systemName: "arrow.turn.down.right")
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(Color.brand)
                            .frame(width: 34, height: 36)
                            .contentShape(Rectangle())
                    }
                    .accessibilityLabel("Insertar dentro de \(command.title)")
                    .accessibilityIdentifier("challenge-inside-\(row.id)")
                }
                Menu {
                    instructionActions(row, slot: slot)
                } label: {
                    Image(systemName: "ellipsis")
                        .font(.system(size: 14, weight: .medium))
                        .foregroundStyle(ChallengePalette.muted)
                        .frame(width: 36, height: 36)
                        .contentShape(Rectangle())
                }
                .accessibilityLabel("Opciones de \(command.title)")
            }
        }
        .background {
            if active && run.error != nil {
                RoundedRectangle(cornerRadius: 8, style: .continuous).fill(Color(0xFFF0F3))
            } else if active {
                RoundedRectangle(cornerRadius: 8, style: .continuous).fill(ChallengePalette.running)
            } else if selected {
                RoundedRectangle(cornerRadius: 8, style: .continuous).fill(ChallengePalette.selection.opacity(0.65))
            }
        }
        .overlay(alignment: .leading) {
            if active {
                RoundedRectangle(cornerRadius: 2)
                    .fill(run.error == nil ? ChallengePalette.runningInk : Color.bad)
                    .frame(width: 3)
                    .padding(.vertical, 5)
                    .allowsHitTesting(false)
            }
        }
        .accessibilityIdentifier("challenge-row-\(row.id)")
    }

    @ViewBuilder private func instructionActions(_ row: ChallengeProgram.Instruction, slot: ChallengeProgram.Slot) -> some View {
        if let calledRoutine = targetRoutine(for: row.command), calledRoutine.id != run.routine {
            Button("Abrir \(calledRoutine.name)", systemImage: "arrow.right.square") {
                drillInto(calledRoutine)
            }
        }
        if row.command.configurable {
            Button("Configurar", systemImage: "slider.horizontal.3") {
                run.playing = false
                panel = .configure(row, slot.block)
            }
        }
        if row.command.hasBody {
            Button("Insertar dentro", systemImage: "arrow.turn.down.right") {
                run.selectSlot(.init(block: .body(row.id), index: 0))
            }
        }
        Button("Eliminar", systemImage: "trash", role: .destructive) { run.remove(at: slot) }
    }

    private func code(_ command: ChallengeCommand) -> Text {
        let keyword: String
        switch command.kind {
        case .condition: keyword = "si"
        case .whileLoop: keyword = "mientras"
        case .repeatLoop: keyword = "repetir"
        case .returnValue: keyword = "regresa"
        case .halt: keyword = "apágate"
        case .stopLoop: keyword = "rompe"
        case .nextLoop: keyword = "continúa"
        case .capture: keyword = "captura el estado"
        case .call: return expressionCode(command.expression)
        case .move: return Text(command.title.lowercased()).foregroundStyle(ChallengePalette.ink)
        }
        let token = Text(keyword).fontWeight(.semibold).foregroundStyle(ChallengePalette.syntax)
        guard let expression = command.expression else { return token }
        let suffix = command.kind == .repeatLoop ? Text(" veces").foregroundStyle(ChallengePalette.muted) : Text("")
        return Text("\(token) \(expressionCode(expression))\(suffix)")
    }

    private func expressionCode(_ expression: ChallengeExpression?) -> Text {
        switch expression {
        case .number(let value):
            return Text("\(value)").fontWeight(.semibold).foregroundStyle(ChallengePalette.number)
        case .name(let name):
            let label = ChallengeOperator.all.first { $0.id == name }?.title.lowercased() ?? name
            return Text(label).foregroundStyle(ChallengePalette.ink)
        case .apply(let name, let args):
            let label = ChallengeOperator.all.first { $0.id == name }?.title.lowercased() ?? name
            let parameters = args.enumerated().reduce(Text("")) { result, argument in
                let separator = Text(argument.offset == 0 ? "" : ", ").foregroundStyle(ChallengePalette.muted)
                return Text("\(result)\(separator)\(expressionCode(argument.element))")
            }
            let function = Text(label).fontWeight(.semibold).foregroundStyle(ChallengePalette.call)
            return Text("\(function)(\(parameters))")
        case nil:
            return Text("")
        }
    }

    // MARK: - Bottom Basic Instructions Bar

    private var instructionBar: some View {
        HStack(spacing: 0) {
            ForEach(Move.allCases, id: \.self) { move in
                Button {
                    run.insert(.init(kind: .move(move)))
                } label: {
                    VStack(spacing: 4) {
                        Image(systemName: move.symbol)
                            .font(.system(size: 16, weight: .medium))
                        Text(move == .left ? "Gira" : move.title)
                            .font(.system(size: 11, weight: .medium))
                    }
                    .foregroundStyle(ChallengePalette.ink)
                    .frame(maxWidth: .infinity, minHeight: 50)
                    .contentShape(Rectangle())
                }
                .accessibilityLabel(move.title)
                .accessibilityIdentifier("challenge-add-\(move.rawValue)")
            }

            Button {
                run.playing = false
                panel = .palette
            } label: {
                VStack(spacing: 4) {
                    Image(systemName: "plus")
                        .font(.system(size: 16, weight: .semibold))
                    Text("Más")
                        .font(.system(size: 11, weight: .semibold))
                }
                .foregroundStyle(Color.brand)
                .frame(maxWidth: .infinity, minHeight: 50)
                .contentShape(Rectangle())
            }
            .accessibilityIdentifier("challenge-more")
        }
        .padding(.horizontal, 8).padding(.top, 6).padding(.bottom, 4)
        .background {
            ChallengePalette.paper
                .overlay(alignment: .top) {
                    Rectangle().fill(ChallengePalette.border.opacity(0.85)).frame(height: 1)
                }
                .ignoresSafeArea(edges: .bottom)
        }
    }

    // MARK: - Sheets

    @ViewBuilder private func sheet(_ panel: Panel) -> some View {
        switch panel {
        case .palette:
            NavigationStack {
                List {
                    let procedures = run.program.routines.filter { $0.result == .void }
                    let names = run.program.routines.map(\.name)
                    let defaultName = "funcion\((1...names.count + 1).first { !names.contains("funcion\($0)") } ?? 1)"
                    Section("Funciones") {
                        NavigationLink {
                            ChallengeRoutineForm(name: defaultName, names: names, embedded: true) { name, parameters, result in
                                if navStack.last != run.routine {
                                    navStack.append(run.routine)
                                }
                                run.addRoutine(name: name, parameters: parameters, result: result)
                                self.panel = nil
                            }
                        } label: {
                            Label("Nueva función", systemImage: "plus.circle.fill")
                                .foregroundStyle(Color.brand)
                                .fontWeight(.semibold)
                                .frame(minHeight: 36)
                        }
                        .accessibilityIdentifier("challenge-new-routine")

                        if let currentRoutine, currentRoutine.result == .void {
                            functionOption(currentRoutine, title: "Llamarse a sí misma")
                        }
                        ForEach(procedures.filter { $0.id != run.routine }) { function in
                            HStack(spacing: 8) {
                                Button {
                                    run.insert(.init(kind: .call, expression: function.call))
                                    self.panel = nil
                                } label: {
                                    Label(function.signature, systemImage: "function")
                                        .frame(maxWidth: .infinity, minHeight: 36, alignment: .leading)
                                        .contentShape(Rectangle())
                                }
                                .buttonStyle(.borderless)
                                .foregroundStyle(ChallengePalette.ink)
                                .accessibilityIdentifier("challenge-call-\(function.name)")

                                Button {
                                    self.panel = nil
                                    drillInto(function)
                                } label: {
                                    Image(systemName: "pencil")
                                        .font(.caption.weight(.semibold))
                                        .foregroundStyle(ChallengePalette.muted)
                                        .frame(width: 34, height: 34)
                                        .contentShape(Rectangle())
                                }
                                .buttonStyle(.borderless)
                                .accessibilityLabel("Editar \(function.name)")
                            }
                        }
                        ForEach(run.program.routines.filter { $0.result != .void && $0.id != run.routine }) { function in
                            Button {
                                self.panel = nil
                                drillInto(function)
                            } label: {
                                Label("Editar \(function.signature)", systemImage: "pencil")
                                    .frame(minHeight: 36)
                            }
                        }
                    }
                    Section("Control de flujo") {
                        option(.repeatLoop, title: "Repetir")
                        option(.condition, title: "Si / Sino")
                        option(.whileLoop, title: "Mientras")
                        if insideLoop {
                            option(.init(kind: .stopLoop))
                            option(.init(kind: .nextLoop))
                        }
                        if let routine = currentRoutine {
                            option(.init(kind: .returnValue,
                                         expression: routine.result == .void ? nil : routine.result.initial))
                        }
                    }
                    Section("Acciones") {
                        ForEach(Move.allCases, id: \.self) { move in
                            option(.init(kind: .move(move)))
                        }
                        option(.init(kind: .halt))
                        option(.init(kind: .capture))
                    }
                }.navigationTitle("Agregar instrucción").navigationBarTitleDisplayMode(.inline)
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) { Button("Cerrar") { self.panel = nil } }
                    }
            }
            .presentationDetents([.medium, .large])
        case .configure(let instruction, let block):
            ChallengeCommandForm(command: instruction.command, routine: currentRoutine, functions: run.program.routines) { command in
                run.configure(instruction.id, in: block, as: command)
            }
        case .calls:
            NavigationStack {
                List(Array(run.calls.reversed().enumerated()), id: \.offset) { index, call in
                    if let target = run.program.routines.first(where: { $0.name == call.name }) {
                        Button {
                            self.panel = nil
                            drillInto(target)
                        } label: {
                            HStack(spacing: 8) {
                                Label(call.title, systemImage: index == 0 ? "arrow.forward.circle.fill" : "arrow.forward.circle")
                                    .font(.system(.body, design: .monospaced))
                                    .foregroundStyle(ChallengePalette.ink)
                                Spacer()
                                Image(systemName: "chevron.right")
                                    .font(.caption.weight(.semibold))
                                    .foregroundStyle(ChallengePalette.muted.opacity(0.55))
                            }
                            .contentShape(Rectangle())
                        }
                    } else {
                        Label(call.title, systemImage: index == 0 ? "arrow.forward.circle.fill" : "arrow.forward.circle")
                            .font(.system(.body, design: .monospaced))
                    }
                }
                .navigationTitle("Pila de llamadas").navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .confirmationAction) { Button("Listo") { self.panel = nil } }
                }
            }
            .presentationDetents([.medium, .large])
        }
    }

    private func option(_ command: ChallengeCommand, title: String? = nil) -> some View {
        Button {
            run.insert(command)
            panel = nil
        } label: {
            Label(title ?? command.title, systemImage: command.symbol).frame(minHeight: 36)
        }
    }

    private func functionOption(_ function: ChallengeRoutine, title: String) -> some View {
        option(.init(kind: .call, expression: function.call), title: title)
            .accessibilityIdentifier("challenge-call-\(function.name)")
    }
}

private enum PlaybackSpeed: String, CaseIterable {
    case quarter, half, normal, double, quadruple

    var label: String {
        switch self {
        case .quarter: "0,25×"
        case .half: "0,5×"
        case .normal: "1×"
        case .double: "2×"
        case .quadruple: "4×"
        }
    }

    var title: String {
        switch self {
        case .quarter: "\(label) · Muy lenta"
        case .half: "\(label) · Lenta"
        case .normal: "\(label) · Normal"
        case .double: "\(label) · Rápida"
        case .quadruple: "\(label) · Muy rápida"
        }
    }

    private var multiplier: Double {
        switch self {
        case .quarter: 0.25
        case .half: 0.5
        case .normal: 1
        case .double: 2
        case .quadruple: 4
        }
    }

    var slower: Self? {
        let all = Self.allCases
        guard let index = all.firstIndex(of: self), index > 0 else { return nil }
        return all[index - 1]
    }

    var faster: Self? {
        let all = Self.allCases
        guard let index = all.firstIndex(of: self), index + 1 < all.count else { return nil }
        return all[index + 1]
    }

    func cadence(baseSteps: UInt32) -> (delay: Duration, steps: UInt32) {
        let scaled = Double(baseSteps) * multiplier
        let steps = max(1, min(baseSteps, UInt32(scaled)))
        let milliseconds = 190 * Double(steps) / scaled
        return (.milliseconds(Int(milliseconds.rounded())), steps)
    }
}

private struct BoardScale {
    let columns: Int
    let rows: Int
}

private struct BoardViewport {
    let columns: Int
    let rows: Int
    let mapWidth: Int
    let mapHeight: Int
    let west: CGFloat
    let south: CGFloat

    var east: CGFloat { west + CGFloat(columns) }
    var north: CGFloat { south + CGFloat(rows) }
    var firstColumn: Int { Int(west) + 1 }
    var firstRow: Int { Int(south) + 1 }
    var center: CGPoint { CGPoint(x: (west + east) / 2, y: (south + north) / 2) }
    var focusCell: FfiCoord {
        let col = min(max(1, Int(floor(center.x)) + 1), mapWidth)
        let row = min(max(1, Int(floor(center.y)) + 1), mapHeight)
        return FfiCoord(x: UInt32(col), y: UInt32(row))
    }

    init(map: ChallengeMap, scale: BoardScale, focus: CGPoint, following robot: CGPoint? = nil) {
        let width = Int(map.config.width), height = Int(map.config.height)
        mapWidth = width
        mapHeight = height
        columns = min(width, scale.columns)
        rows = min(height, scale.rows)
        west = Self.origin(focus: focus.x, robot: robot?.x, span: columns, length: width)
        south = Self.origin(focus: focus.y, robot: robot?.y, span: rows, length: height)
    }

    func contains(_ coord: FfiCoord) -> Bool {
        let x = CGFloat(coord.x), y = CGFloat(coord.y)
        return x > west && x - 1 < east && y > south && y - 1 < north
    }

    static func worldPoint(_ coord: FfiCoord) -> CGPoint {
        CGPoint(x: CGFloat(coord.x) - 0.5, y: CGFloat(coord.y) - 0.5)
    }

    private static func origin(focus: CGFloat, robot: CGFloat?, span: Int, length: Int) -> CGFloat {
        let spanWidth = CGFloat(span)
        var requested = focus - spanWidth / 2
        if let robot {
            let margin = min(1.5, spanWidth / 2)
            requested = min(max(requested, robot - spanWidth + margin), robot - margin)
        }
        return min(max(0, requested), CGFloat(length - span))
    }
}

private struct ChallengeBoard: View {
    let map: ChallengeMap
    let frame: ChallengeFrame
    let viewport: BoardViewport

    var body: some View {
        GeometryReader { geometry in
            let cell = CGSize(width: geometry.size.width / CGFloat(viewport.columns),
                              height: geometry.size.height / CGFloat(viewport.rows))
            grid(cell: cell, size: geometry.size)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Tablero")
        .accessibilityValue(accessibleWorld)
        .accessibilityIdentifier("challenge-board")
    }

    private var accessibleWorld: String {
        let beepers = frame.beepers.filter { viewport.contains($0.coord) }.map {
            "Zumbador en columna \($0.coord.x), fila \($0.coord.y)."
        }.joined(separator: " ")
        return "Karel en columna \(frame.position.x), fila \(frame.position.y). " +
            "Vista desde columna \(viewport.firstColumn), fila \(viewport.firstRow). \(beepers)"
    }

    private func grid(cell: CGSize, size: CGSize) -> some View {
        let width = size.width, height = size.height
        let symbol = min(cell.width, cell.height)
        let hidesDetail = symbol < 7
        return ZStack {
            Color.white
            if viewport.contains(map.goal) {
                Color.goalTint.frame(width: cell.width, height: cell.height).position(center(map.goal, cell: cell))
            }
            gridLines(cell: cell, size: size, referenceOnly: false)
                .stroke(hidesDetail ? ChallengePalette.grid.opacity(0.75) : ChallengePalette.grid, lineWidth: hidesDetail ? 0.5 : 0.8)
            if symbol < 12 {
                gridLines(cell: cell, size: size, referenceOnly: true)
                    .stroke(ChallengePalette.gridMajor, lineWidth: 0.8)
            }
            Path { path in
                for edge in map.config.walls {
                    let mid = center(edge.coord, cell: cell)
                    switch edge.side {
                    case .north:
                        path.move(to: CGPoint(x: mid.x - cell.width / 2, y: mid.y - cell.height / 2))
                        path.addLine(to: CGPoint(x: mid.x + cell.width / 2, y: mid.y - cell.height / 2))
                    case .east:
                        path.move(to: CGPoint(x: mid.x + cell.width / 2, y: mid.y - cell.height / 2))
                        path.addLine(to: CGPoint(x: mid.x + cell.width / 2, y: mid.y + cell.height / 2))
                    }
                }
                if viewport.west == 0 {
                    path.move(to: CGPoint(x: 1, y: 0))
                    path.addLine(to: CGPoint(x: 1, y: height))
                }
                if viewport.east == CGFloat(map.config.width) {
                    path.move(to: CGPoint(x: width - 1, y: 0))
                    path.addLine(to: CGPoint(x: width - 1, y: height))
                }
                if viewport.south == 0 {
                    path.move(to: CGPoint(x: 0, y: height - 1))
                    path.addLine(to: CGPoint(x: width, y: height - 1))
                }
                if viewport.north == CGFloat(map.config.height) {
                    path.move(to: CGPoint(x: 0, y: 1))
                    path.addLine(to: CGPoint(x: width, y: 1))
                }
            }.stroke(ChallengePalette.wall, style: StrokeStyle(lineWidth: max(1.35, symbol * 0.08), lineCap: .round))
            if viewport.contains(map.goal) && frame.position != map.goal && !frame.beepers.contains(where: { $0.coord == map.goal }) {
                glyph("goal", max(12, symbol * 0.68)).position(center(map.goal, cell: cell))
            }
            if viewport.contains(frame.position) {
                glyph("mark", max(11, symbol * 0.8)).rotationEffect(.degrees(angle))
                    .position(center(frame.position, cell: cell))
            }
            ForEach(frame.beepers.filter { viewport.contains($0.coord) }, id: \.coord) { beeper in
                ZStack {
                    glyph("beeper", max(5.5, symbol * 0.47))
                    if !hidesDetail, beeper.count != .finite(count: 1) {
                        let label: String = switch beeper.count {
                        case .finite(let count): String(count)
                        case .infinite: "∞"
                        }
                        Text(label).font(.system(size: symbol * 0.26, weight: .bold, design: .rounded)).foregroundStyle(Color.chip)
                    }
                }
                .position(center(beeper.coord, cell: cell))
            }
        }
        .frame(width: width, height: height)
        .clipped()
        .overlay(alignment: .top) { Rectangle().fill(ChallengePalette.border.opacity(0.8)).frame(height: 1) }
        .overlay(alignment: .bottom) { Rectangle().fill(ChallengePalette.border.opacity(0.8)).frame(height: 1) }
    }

    private func gridLines(cell: CGSize, size: CGSize, referenceOnly: Bool) -> Path {
        Path { path in
            for column in viewport.firstColumn..<Int(ceil(viewport.east))
            where !referenceOnly || column.isMultiple(of: 5) {
                let x = cell.width * (CGFloat(column) - viewport.west)
                path.move(to: CGPoint(x: x, y: 0))
                path.addLine(to: CGPoint(x: x, y: size.height))
            }
            for row in viewport.firstRow..<Int(ceil(viewport.north))
            where !referenceOnly || row.isMultiple(of: 5) {
                let y = cell.height * (viewport.north - CGFloat(row))
                path.move(to: CGPoint(x: 0, y: y))
                path.addLine(to: CGPoint(x: size.width, y: y))
            }
        }
    }

    private func center(_ coord: FfiCoord, cell: CGSize) -> CGPoint {
        let point = BoardViewport.worldPoint(coord)
        return CGPoint(x: (point.x - viewport.west) * cell.width,
                       y: (viewport.north - point.y) * cell.height)
    }

    private var angle: Double {
        switch frame.direction {
        case .east: 0
        case .north: -90
        case .west: 180
        case .south: 90
        }
    }
}
#endif
