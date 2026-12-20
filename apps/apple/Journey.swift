import SwiftUI

private struct LessonButton: ButtonStyle {
    var primary = false
    var selected = false
    @Environment(\.isEnabled) private var enabled
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: 15, weight: .semibold))
            .multilineTextAlignment(.leading)
            .foregroundStyle(primary ? Color.white : selected ? Color.brand : Color.ink)
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 50)
            .background(primary ? Color.brand : selected ? Color.goalTint : .white,
                        in: RoundedRectangle(cornerRadius: 13))
            .overlay(RoundedRectangle(cornerRadius: 13).strokeBorder(
                selected ? Color.brand : primary ? .clear : Color(0xDEDBEB), lineWidth: selected ? 1.6 : 1))
            .contentShape(Rectangle())
            .opacity(!enabled ? 0.42 : configuration.isPressed ? 0.72 : 1)
    }
}

struct Journey: View {
    @State private var lesson = Lesson()
    @State private var faro = false
    private var stage: Stage { lesson.stage }
    private var frame: FaroFrame? { lesson.frame }
    private var editable: Bool { stage == .refute && !lesson.moved && lesson.step == 0 }
    private var watching: Bool {
        stage != .build && (lesson.playing || (stage != .practice && lesson.step > 0 && !lesson.ended))
    }

    var body: some View {
        VStack(spacing: 0) {
            header
            if stage == .finish {
                finish
            } else if let run = lesson.run {
                HStack(spacing: 52) {
                    VStack(spacing: 20) {
                        HStack {
                            Label {
                                Text("Mochila  \(frame?.bag ?? 0)").monospacedDigit()
                            } icon: { glyph("bag", 23) }
                            Spacer()
                            if watching || (stage == .build && lesson.step > 0) {
                                Text(frame?.action ?? "").foregroundStyle(Color.brand)
                            } else if stage == .practice {
                                Button { lesson.undo() } label: {
                                    Label("Deshacer", systemImage: "arrow.uturn.backward")
                                }.disabled(lesson.moves.isEmpty).keyboardShortcut("z", modifiers: .command)
                            }
                        }.padding(.leading, 20).font(.system(size: 15, weight: .semibold)).foregroundStyle(Color.muted)
                        Board(run: run, step: lesson.step, editable: editable,
                              trail: lesson.usedManual ? [] : nil, selected: lesson.source) { lesson.relocate($0) }
                    }.frame(maxWidth: 570)
                    VStack(alignment: .leading, spacing: 18) {
                        progress
                        if watching {
                            Text("En recorrido").font(.system(size: 28, weight: .bold))
                            ProgressView(value: Double(lesson.step), total: Double(max(1,run.frames.count-1)))
                            primary(lesson.playing ? "Pausar" : "Continuar", lesson.playing ? "pause.fill" : "play.fill") {
                                if lesson.playing { lesson.pause() } else { lesson.play() }
                            }
                        } else {
                            panel
                            if !lesson.message.isEmpty && stage != .practice {
                                Text(lesson.message).foregroundStyle(lesson.solved ? Color.brand : Color.muted)
                                    .fixedSize(horizontal: false, vertical: true)
                            }
                            if stage == .practice && !lesson.delivered {
                                Button { lesson.next() } label: {
                                    HStack { Text(nextTitle); Image(systemName: "arrow.right") }
                                        .frame(maxWidth: .infinity, minHeight: 50).contentShape(Rectangle())
                                }.foregroundStyle(Color.muted).font(.system(size: 15, weight: .medium))
                            } else if lesson.solved || stage == .practice {
                                primary(nextTitle, "arrow.right") { lesson.next() }
                            }
                        }
                    }.frame(width: 330, alignment: .leading)
                }.frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                Spacer()
                Text(lesson.message)
                Button("Reintentar") { lesson.enter(stage) }.buttonStyle(LessonButton()).frame(width: 220)
                Spacer()
            }
        }
        .padding(.horizontal, 42).padding(.vertical, 24)
        .font(.system(size: 16)).foregroundStyle(Color.ink).tint(.brand).buttonStyle(.plain)
        .background(Color.paper.ignoresSafeArea()).preferredColorScheme(.light)
        .sheet(isPresented: $faro) {
            VStack {
                HStack { Spacer(); Button("Volver al recorrido") { faro = false }.padding() }
                Mission()
            }.frame(width: 980, height: 715)
        }
        .task(id: lesson.revision) {
            while lesson.playing {
                do { try await Task.sleep(for: .milliseconds(stage == .build ? 480 : 220)) }
                catch { return }
                guard !Task.isCancelled else { return }
                lesson.advance()
            }
        }
        #if DEBUG
        .onAppear {
            if let name = ProcessInfo.processInfo.environment["KAREL_STAGE"], let stage = Stage(rawValue: name) {
                lesson.enter(stage)
            }
        }
        #endif
    }

    private var header: some View {
        HStack(spacing: 10) {
            glyph("mark", 33)
            Text("Karel").font(.system(size: 26, weight: .bold, design: .rounded))
            Spacer()
            if stage != .finish {
                Button { lesson.enter(stage) } label: {
                    Image(systemName: "arrow.counterclockwise").frame(width: 38, height: 38).contentShape(Rectangle())
                }.help("Reiniciar esta actividad").accessibilityLabel("Reiniciar esta actividad")
            }
            Menu {
                ForEach(Stage.allCases.dropLast(), id: \.self) { item in
                    Button { lesson.enter(item) } label: {
                        Label(item.rawValue, systemImage: lesson.completed.contains(item) ? "checkmark.circle.fill" : "circle")
                    }
                }
                Divider()
                Button("Ruta del faro · libre") { lesson.pause(); faro = true }
            } label: {
                Label("Recorrido", systemImage: "list.bullet").padding(.horizontal, 6)
            }.menuStyle(.button).buttonStyle(.plain).fixedSize()
        }.font(.system(size: 15, weight: .semibold))
    }

    private var nextTitle: String {
        switch stage {
        case .practice: lesson.delivered ? "Empezar los retos" : "Ya sé mover a Karel"
        case .build: "Ir a Predice"
        case .predict: "Ir a Refuta"
        case .refute: "Reparar la regla"
        case .repair: "Ir a Audita"
        case .audit: lesson.auditIndex == 0 ? "Otra solución" : "Ver mi recorrido"
        case .finish: "Volver a empezar"
        }
    }

    private var progress: some View {
        HStack(spacing: 7) {
            Text(stage.rawValue)
            if stage != .practice {
                Spacer()
                ForEach(Stage.allCases.dropFirst().dropLast(), id: \.self) { item in
                    Capsule().fill(item == stage || lesson.completed.contains(item) ? Color.brand : Color(0xDED9F5))
                        .frame(width: item == stage ? 22 : 9, height: 7)
                }
            }
        }.foregroundStyle(Color.brand).font(.system(size: 16, weight: .bold))
    }

    private func heading(_ title: String, _ detail: String) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(title).font(.system(size: 28, weight: .bold)).tracking(-0.6)
            Text(detail).foregroundStyle(Color.muted).lineSpacing(3).frame(minHeight: 44, alignment: .topLeading)
        }.fixedSize(horizontal: false, vertical: true)
    }

    private func primary(_ label: String, _ icon: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack { Text(label); Image(systemName: icon) }
        }.buttonStyle(LessonButton(primary: true))
    }

    private var forwardSymbol: String {
        switch frame?.heading {
        case .west: "arrow.left"
        case .south: "arrow.down"
        case .east: "arrow.right"
        default: "arrow.up"
        }
    }

    private var keypad: some View {
        LazyVGrid(columns: [.init(.flexible()), .init(.flexible())], spacing: 10) {
            ForEach(Move.allCases, id: \.self) { move in
                let recommended = stage == .practice && frame.map { Playground.guide($0).0 == move } == true
                Button { lesson.command(move) } label: {
                    HStack(spacing: 8) {
                        Image(systemName: move == .forward && stage == .practice ? forwardSymbol : move.symbol)
                            .foregroundStyle(recommended ? Color.white : Color.brand).frame(width: 20)
                        Text(move == .left ? "Gira" : move.title)
                        Spacer()
                    }
                }.help(move.title).accessibilityLabel(move.title).buttonStyle(LessonButton(primary: recommended))
            }
        }
    }

    private var plan: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text("Tu programa").fontWeight(.semibold)
                Spacer()
                if let selected = lesson.selectedInstruction {
                    Button("Quitar paso", systemImage: "trash") { lesson.removeInstruction() }
                        .font(.system(size: 13, weight: .medium))
                        .help("Quitar el paso \(selected + 1)")
                }
            }
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 5), count: 8), spacing: 6) {
                ForEach(lesson.moves.indices, id: \.self) { index in
                    let move = lesson.moves[index]
                    let active = lesson.step == index + 1
                    let selected = lesson.selectedInstruction == index
                    Button {
                        lesson.selectInstruction(index)
                    } label: {
                        Image(systemName: move.symbol)
                            .font(.system(size: 16, weight: .semibold))
                            .foregroundStyle(active ? Color.white : Color.brand)
                            .frame(maxWidth: .infinity, minHeight: 38)
                            .background(active ? Color.brand : Color.goalTint, in: RoundedRectangle(cornerRadius: 9))
                            .overlay(RoundedRectangle(cornerRadius: 9).strokeBorder(selected ? Color.brand : .clear, lineWidth: 2))
                            .contentShape(Rectangle())
                    }
                    .help("Paso \(index + 1) · \(move.title)")
                    .accessibilityLabel("Paso \(index + 1), \(move.title)")
                    .accessibilityAddTraits(selected ? .isSelected : [])
                    .accessibilityValue(active ? "Paso mostrado en el tablero" : "")
                    .disabled(lesson.playing)
                }
            }
            if lesson.moves.isEmpty {
                Text("Toca una acción para agregar el primer paso.")
                    .font(.system(size: 13)).foregroundStyle(Color.muted)
            } else if let selected = lesson.selectedInstruction {
                Text("Elige una acción para cambiar el paso \(selected + 1).")
                    .font(.system(size: 13)).foregroundStyle(Color.muted)
            } else if lesson.step == 0 && !lesson.playing {
                Text("Selecciona un paso para editarlo.")
                    .font(.system(size: 13)).foregroundStyle(Color.muted)
            }
        }
    }

    private var playback: some View {
        HStack(spacing: 8) {
            primary(
                lesson.playing ? "Pausar" : lesson.ended ? "Repetir" : lesson.step == 0 ? "Ejecutar" : "Continuar",
                lesson.playing ? "pause.fill" : "play.fill"
            ) {
                if lesson.playing { lesson.pause() } else { lesson.play() }
            }.disabled(lesson.moves.isEmpty)
            playbackButton("Retroceder un paso", "backward.end", enabled: lesson.step > 0) {
                lesson.stepPlanBackward()
            }
            playbackButton("Avanzar un paso", "forward.end", enabled: !lesson.moves.isEmpty && !lesson.playing && !lesson.ended) {
                lesson.stepPlanForward()
            }
            playbackButton("Volver al inicio del programa", "arrow.counterclockwise", enabled: lesson.step > 0) {
                lesson.rewindPlan()
            }
        }
    }

    private func playbackButton(_ title: String, _ icon: String, enabled: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: icon).font(.system(size: 14, weight: .semibold))
        }
        .buttonStyle(LessonButton())
        .frame(width: 40)
        .disabled(!enabled)
        .help(title)
        .accessibilityLabel(title)
    }

    @ViewBuilder private var panel: some View {
        switch stage {
        case .practice:
            heading("Entrega el zumbador", lesson.message.isEmpty ? frame.map { Playground.guide($0).1 } ?? "" : lesson.message)
            keypad
        case .build:
            heading("Planea la entrega", "Arma los pasos para llevar el zumbador a la bandera y dejarlo ahí.")
            plan
            keypad.disabled(lesson.playing)
            playback
        case .predict:
            heading("¿Cuántos recogerá?", "Karel sigue la línea. En cada casilla, si hay zumbadores, recoge uno y sigue.")
            if !lesson.solved {
                HStack {
                    ForEach(0...2, id: \.self) { n in
                        Button("\(n)") { lesson.choose(n); lesson.step = 0 }
                            .buttonStyle(LessonButton(selected: lesson.choice == n))
                    }
                }
                primary("Comprobar", "play.fill") { lesson.play() }.disabled(lesson.choice == nil || lesson.ended)
            }
        case .refute: refute
        case .repair:
            heading("Cambia la regla", "Elige qué hará Karel en cada casilla para recoger todos los zumbadores.")
            if !lesson.solved {
                options(["Si hay alguno, recoge uno.", "Mientras haya, recoge uno.", "Recoge todos salvo en la meta."])
                primary("Probar la regla", "play.fill") { lesson.play() }.disabled(lesson.choice == nil || lesson.ended)
            }
        case .audit: audit
        case .finish: EmptyView()
        }
    }

    private func options(_ labels: [String]) -> some View {
        VStack(spacing: 8) {
            ForEach(labels.indices, id: \.self) { i in
                Button { lesson.choose(i) } label: {
                    HStack {
                        Text(labels[i]).fixedSize(horizontal: false, vertical: true)
                        Spacer()
                        if let ok = lesson.tests[i] {
                            Image(systemName: ok ? "checkmark.circle.fill" : "xmark.circle.fill")
                                .foregroundStyle(ok ? Color.brand : Color.bad)
                        }
                    }
                }.buttonStyle(LessonButton(selected: lesson.choice == i))
            }
        }
    }

    @ViewBuilder private var refute: some View {
        if lesson.ended && lesson.run?.defect != nil {
            heading("Encontraste un fallo", "¿Por qué quedó un zumbador?")
            if !lesson.solved {
                Button("La mochila admite solo uno.") { lesson.explain(false) }.buttonStyle(LessonButton())
                Button("Solo recoge uno por casilla.") { lesson.explain(true) }.buttonStyle(LessonButton())
            }
        } else {
            heading("Haz que falle", "Karel sigue recogiendo uno por casilla ocupada. Mueve un solo zumbador para que quede alguno sin recoger.")
            if lesson.moved {
                if !lesson.ended { primary("Probar mi mapa", "play.fill") { lesson.play() } }
                Button("Volver a mover") { lesson.enter(.refute) }.buttonStyle(LessonButton())
            } else {
                Text(lesson.source == nil ? "Selecciona un zumbador en el mapa." : "Elige otra casilla de la línea punteada.")
                    .foregroundStyle(Color.brand).fontWeight(.semibold)
                Button("Dame una pista") {
                    lesson.message = "¿Pueden compartir casilla los dos zumbadores?"
                }.foregroundStyle(Color.muted)
            }
        }
    }

    @ViewBuilder private var audit: some View {
        heading("Solución \(lesson.auditIndex + 1) de 2", "¿Recoge todo en los tres mapas? Elige una prueba y observa la mochila.")
        if !lesson.solved {
            options(["Separados", "Juntos", "Uno en la bandera"])
            if !lesson.ended {
                primary("Probar mapa", "play.fill") { lesson.play() }.disabled(lesson.choice == nil)
            }
            if !lesson.tests.isEmpty {
                VStack(spacing: 8) {
                    Button("Sí, recogió dos en los tres mapas.") { lesson.judge(true) }.buttonStyle(LessonButton())
                    Button("No, dejó uno en la bandera.") { lesson.judge(false) }.buttonStyle(LessonButton())
                }
            }
        }
    }

    private var finish: some View {
        VStack(spacing: 22) {
            Spacer()
            glyph("goal", 75)
            Text("Tu recorrido").font(.system(size: 32, weight: .bold))
            ForEach(Stage.allCases.dropFirst().dropLast(), id: \.self) { item in
                Button { lesson.enter(item) } label: {
                    HStack {
                        Image(systemName: lesson.completed.contains(item) ? "checkmark.circle.fill" : "circle")
                            .foregroundStyle(Color.brand)
                        Text(item.rawValue)
                        Spacer()
                        Image(systemName: "chevron.right").foregroundStyle(Color.muted)
                    }.frame(width: 290)
                }
            }
            primary("Volver a explorar", "arrow.clockwise") { lesson.restart() }.frame(width: 310)
            Button("Ruta del faro · libre") { faro = true }.foregroundStyle(Color.brand)
            Spacer()
        }.frame(maxWidth: .infinity)
    }
}
