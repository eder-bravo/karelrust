import SwiftUI
import ImageIO

extension Color {
    init(_ hex: Int) {
        self.init(red: Double(hex >> 16)/255, green: Double((hex >> 8) & 255)/255, blue: Double(hex & 255)/255)
    }
    static let paper = Color(0xF9F9FC), ink = Color(0x211C39), muted = Color(0x605D78)
    static let brand = Color(0x6041DB), chip = Color(0x462D08)
    static let bad = Color(0xA71943), goalTint = Color(0xF0ECFF)
}

// The same SVG masters supply the board, toolbar and launcher.
private let glyphs: [String: CGImage] = {
    let names = ["mark", "beeper", "error", "goal", "bag", "play"]
    return Dictionary(uniqueKeysWithValues: names.map { name in
        guard let url = Bundle.main.url(forResource: "karel-\(name)", withExtension: "png"),
              let source = CGImageSourceCreateWithURL(url as CFURL, nil),
              let image = CGImageSourceCreateImageAtIndex(source, 0, nil) else {
            preconditionFailure("Missing or invalid Karel asset \(name)")
        }
        return (name, image)
    })
}()

func glyph(_ name: String, _ size: CGFloat) -> some View {
    Image(decorative: glyphs[name]!, scale: 1)
        .resizable().interpolation(.high).frame(width: size, height: size)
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

enum Rule: String, CaseIterable {
    case once = "if_pick_one", all = "while_pick_all", skip = "clear_all_except_last"
    var title: String {
        switch self {
        case .once: "Si hay fichas, recoge una"
        case .all: "Mientras haya fichas, recoge una"
        case .skip: "Recoge todas excepto en la meta"
        }
    }
}

struct Board: View {
    let run: FaroReplay
    let step: Int
    let editable: Bool
    var trail: [FfiCoord]? = nil
    var selected: Int? = nil
    let edit: (Int) -> Void
    private var frame: FaroFrame { run.frames[step] }
    private var angle: Double {
        switch frame.heading {
        case .east: 0
        case .north: -90
        case .west: 180
        case .south: 90
        }
    }
    @ViewBuilder private func marker(_ i: Int, _ w: CGFloat) -> some View {
        let c = run.path[i], count = frame.cells[i]
        let here = c == frame.position, last = i == run.path.count-1
        let failed = c == run.defect && step == run.frames.count-1
        let symbol = min(76, w)
        let content = ZStack {
            if selected == i {
                RoundedRectangle(cornerRadius: 10).strokeBorder(Color.brand, lineWidth: 3).padding(3)
            }
            if failed && !last { Color(0xFFF0F3) }
            if here {
                glyph("mark", symbol * 0.83).rotationEffect(.degrees(angle))
            } else if last {
                glyph("goal", symbol * 0.74)
            }
            if count > 0 {
                glyph(failed ? "error" : "beeper", symbol * 0.44)
                Text("\(count)")
                    .font(.system(size: symbol * 0.28, weight: .bold, design: .rounded))
                    .monospacedDigit().foregroundStyle(failed ? Color.bad : Color.chip)
            }
        }
        .frame(width: w, height: w).contentShape(Rectangle())
        let label = "Casilla \(c.x), \(c.y). \(count) \(count == 1 ? "zumbador" : "zumbadores")\(here ? ", Karel" : "")\(last ? ", meta" : "")"
        if editable {
            Button { edit(i) } label: { content }
                .buttonStyle(.plain)
                .accessibilityLabel(label)
                .accessibilityAddTraits(selected == i ? .isSelected : [])
        } else {
            content.accessibilityElement(children: .ignore).accessibilityLabel(label)
        }
    }

    var body: some View {
        let cols = Int(run.width), rows = Int(run.height)
        GeometryReader { proxy in
            let w = (proxy.size.width-26)/CGFloat(cols)
            let width = w*CGFloat(cols), height = w*CGFloat(rows)
            let center: (FfiCoord) -> CGPoint = { c in
                CGPoint(x: (CGFloat(c.x)-0.5)*w, y: (CGFloat(run.height-c.y)+0.5)*w)
            }
            ZStack(alignment: .topLeading) {
                Color.white
                if let goal = run.path.last {
                    Color.goalTint.frame(width: w, height: w).position(center(goal))
                }
                Path { p in
                    for i in 1..<cols {
                        p.move(to: CGPoint(x: CGFloat(i)*w, y: 0))
                        p.addLine(to: CGPoint(x: CGFloat(i)*w, y: height))
                    }
                    for i in 1..<rows {
                        p.move(to: CGPoint(x: 0, y: CGFloat(i)*w))
                        p.addLine(to: CGPoint(x: width, y: CGFloat(i)*w))
                    }
                }.stroke(Color(0xE4E3EF))
                Path { p in
                    for (i,c) in (trail ?? run.path).enumerated() {
                        let point = center(c)
                        if i == 0 { p.move(to: point) } else { p.addLine(to: point) }
                    }
                }.stroke(Color(0xB3A5F5), style: StrokeStyle(lineWidth: 2.1, lineCap: .round, lineJoin: .round, dash: [2, 6]))
                ForEach(run.path.indices, id: \.self) { i in
                    marker(i, w).position(center(run.path[i]))
                }
                ForEach(0..<cols, id: \.self) { i in
                    Text("\(i+1)").position(x: (CGFloat(i)+0.5)*w, y: height+16)
                }
                ForEach(0..<rows, id: \.self) { i in
                    Text("\(rows-i)").position(x: -14, y: (CGFloat(i)+0.5)*w)
                }
            }.frame(width: width, height: height)
                .font(.system(size: 12, weight: .medium, design: .rounded)).foregroundStyle(Color.muted)
                .overlay(Rectangle().stroke(Color(0xADAAC5), lineWidth: 1.1))
                .offset(x: 22,y: 1)
        }.aspectRatio(CGFloat(cols)/CGFloat(rows), contentMode: .fit)
    }
}

struct Mission: View {
    @State private var rule = Rule.once
    @State private var replay: FaroReplay?
    @State private var refute = false
    @State private var large = true
    @State private var guess = 0
    @State private var step = 0
    @State private var playing = false
    @State private var error = false
    @State private var started = false
    @State private var help = false
    @State private var ticker = UUID()
    #if os(macOS)
    private let desktop = true
    #else
    private let desktop = false
    #endif

    private func pause() {
        playing = false
        ticker = UUID()
    }
    private func load(_ cells: [UInt32]? = nil) {
        pause()
        do {
            let run = try routeReplay(rule: rule.rawValue, cells: cells, large: large)
            step = 0
            started = false
            guess = 0
            replay = run
            error = false
        } catch { self.error = true }
    }

    private func play() {
        started = true
        playing.toggle()
        ticker = UUID()
    }

    private var header: some View {
        HStack(spacing: 10) {
            glyph("mark", 34)
            Text("Ruta del faro").font(.system(size: desktop ? 25 : 23, weight: .bold))
            Spacer()
            Menu {
                Button("Restaurar mapa",systemImage:"arrow.counterclockwise") { load() }
                Picker("Tablero", selection: Binding(get: {large},set: {large = $0; load()})) {
                    Text("7 × 7").tag(true)
                    Text("4 × 3").tag(false)
                }
                Button("Cómo jugar",systemImage:"questionmark.circle") { pause(); help = true }
            } label: {
                Image(systemName:"ellipsis").font(.system(size: 20,weight: .semibold))
                    .frame(width: 44,height: 44).contentShape(Rectangle())
            }.menuStyle(.button).buttonStyle(.plain).menuIndicator(.hidden).fixedSize()
                .accessibilityLabel("Opciones de la misión")
        }
        .alert("Ruta del faro",isPresented: $help) {
            Button("Listo") {}
        } message: {
            Text("Karel sigue la ruta punteada hasta la bandera. El objetivo es recoger todas las fichas. En Predice, elige cuántas recogerá. En Refuta, toca la ruta y busca el mapa más sencillo que haga fallar la regla.")
        }
    }

    private func mode(_ run: FaroReplay) -> some View {
        HStack {
            Menu {
                Button("Predice") { refute = false; load(run.frames[0].cells) }
                Button("Refuta") { refute = true; load(run.frames[0].cells) }
            } label: {
                HStack(spacing: 6) {
                    Text(refute ? "Refuta" : "Predice")
                    Image(systemName: "chevron.down").font(.system(size: 12, weight: .bold))
                }.foregroundStyle(Color.brand).font(.system(size: 17, weight: .semibold))
                    .frame(minHeight: 44)
            }.menuStyle(.button).buttonStyle(.plain).menuIndicator(.hidden).fixedSize()
            Spacer()
            HStack(spacing: 6) {
                glyph("bag", 25)
                Text("\(run.frames[step].bag)").font(.system(size: 18,weight: .semibold,design:.rounded))
            }.accessibilityElement(children:.ignore).accessibilityLabel("Mochila con \(run.frames[step].bag) fichas")
        }
    }

    private func board(_ run: FaroReplay) -> some View {
        Board(run: run, step: step, editable: refute && !started) { i in
            var cells = run.frames[0].cells
            cells[i] = (cells[i]+1) % 3
            if cells.allSatisfy({$0 == 0}) { error = true } else { load(cells) }
        }
    }

    private func icon(_ icon: String, disabled: Bool = false, _ tap: @escaping () -> Void) -> some View {
        Button(action: tap) {
            Image(systemName: icon).font(.system(size: 17, weight: .semibold))
                .frame(width: 44, height: 46).contentShape(Rectangle()).foregroundStyle(Color.brand)
        }.disabled(disabled).opacity(disabled ? 0.35 : 1)
    }

    @ViewBuilder private func controls(_ run: FaroReplay) -> some View {
        let frame = run.frames[step]
        let last = run.frames.count-1
        let end = step == last
        let total = Int(run.frames[0].cells.reduce(0,+))
        VStack(spacing: desktop ? 26 : 18) {
            Menu {
                ForEach(Rule.allCases, id: \.self) { r in
                    Button(r.title) { rule = r; load(run.frames[0].cells) }
                }
            } label: {
                HStack(spacing: 8) {
                    Text(rule.title).multilineTextAlignment(.leading)
                    Image(systemName: "chevron.down").font(.system(size: 12,weight:.bold))
                }.foregroundStyle(Color.muted).font(.system(size: 16, weight: .medium)).frame(minHeight: 44)
            }.menuStyle(.button).buttonStyle(.plain).menuIndicator(.hidden).fixedSize(horizontal: false, vertical: true)
            if !started {
                if refute {
                    Text(error ? "Deja al menos una ficha." : "Toca la ruta para cambiar las fichas.")
                        .foregroundStyle(error ? Color.bad : Color.ink).frame(minHeight:46)
                        .fixedSize(horizontal:false,vertical:true)
                } else {
                    HStack(spacing: 6) {
                        Text("¿Cuántas recogerá?").font(.system(size: 18, weight: .semibold)).minimumScaleFactor(0.85)
                        Spacer(minLength: 2)
                        HStack(spacing: 0) {
                            icon("minus", disabled: guess == 0) { guess -= 1 }.accessibilityLabel("Restar")
                            Text("\(guess)").font(.system(size: 20, weight: .bold, design: .rounded)).frame(minWidth: 26)
                            icon("plus", disabled: guess == total) { guess += 1 }.accessibilityLabel("Sumar")
                        }.background(Color(0xEEEBFC), in: RoundedRectangle(cornerRadius: 15))
                    }
                }
            } else if end {
                // Keep the two-line verdict within the same row as the step status.
                VStack(spacing: 2) {
                    Text(run.inconclusive ? "Prueba inconclusa" : refute ? (run.defect == nil ? "La regla pasó esta prueba" : run.minimal ? "Contraejemplo mínimo" : "Encontraste un fallo") : (Int(frame.bag) == guess ? "Acertaste" : "Predijiste \(guess) y recogió \(frame.bag)"))
                        .font(.system(size: 20, weight: .semibold))
                    if let d = run.defect {
                        Text("¿Qué pasó en (\(d.x), \(d.y))?").foregroundStyle(Color.bad)
                    } else if !run.inconclusive {
                        Text("¿Pasará lo mismo en otro mapa?").foregroundStyle(Color.muted)
                    }
                }.font(.system(size: 16)).frame(minHeight:46)
            } else {
                HStack {
                    Text(frame.action).font(.system(size: 18,weight:.semibold))
                    Spacer()
                    Text("\(step) / \(last)").monospacedDigit().foregroundStyle(Color.muted)
                }.frame(minHeight:46)
            }
            HStack(spacing: 12) {
                if started {
                    icon("chevron.left", disabled: step == 0) { pause(); step -= 1 }.accessibilityLabel("Retroceder")
                }
                Button {
                    if end { load(run.frames[0].cells) } else { play() }
                } label: {
                    HStack(spacing: 8) {
                        if end || playing {
                            Image(systemName: end ? "arrow.counterclockwise" : "pause.fill")
                                .accessibilityHidden(true)
                        } else { glyph("play", 18) }
                        Text(end ? "Otra vez" : playing ? "Pausar" : started ? "Continuar" : refute ? "Probar mapa" : "Comprobar")
                    }
                        .font(.system(size: 17, weight: .semibold)).frame(maxWidth: .infinity, minHeight: 54)
                        .background(Color.brand, in: RoundedRectangle(cornerRadius: 15)).foregroundStyle(.white)
                }
                if started {
                    icon("chevron.right", disabled: end) { pause(); step += 1 }.accessibilityLabel("Avanzar")
                }
            }
        }
    }
    var body: some View {
        GeometryReader { geo in
            ScrollView {
                VStack(spacing: desktop ? 28 : 16) {
                    header
                    if let run = replay {
                        if desktop {
                            HStack(spacing: 54) {
                                board(run).frame(maxWidth: 555)
                                VStack(spacing: 24) {
                                    mode(run)
                                    Divider()
                                    controls(run)
                                }.frame(width: 324)
                            }.frame(maxWidth: .infinity)
                        } else {
                            Spacer(minLength: 0)
                            mode(run)
                            board(run).frame(maxWidth: 495)
                            Spacer(minLength: 0)
                            controls(run)
                        }
                    } else if error { Text("No se pudo cargar la misión.") }
                }.padding(.horizontal, desktop ? 44 : 22).padding(.vertical, desktop ? 22 : 15)
                    .frame(minHeight: desktop ? nil : geo.size.height)
            }
        }
        .foregroundStyle(Color.ink).buttonStyle(.plain).tint(.brand)
        .background(Color.paper.ignoresSafeArea()).preferredColorScheme(.light)
        .onAppear {
            let args = CommandLine.arguments
            refute = args.contains("--refuta")
            large = !args.contains("--classic")
            load()
            #if DEBUG
            if let index = args.firstIndex(of: "--step"), index + 1 < args.count,
               let requested = Int(args[index + 1]), replay?.frames.indices.contains(requested) == true {
                started = true
                step = requested
            }
            #endif
            if args.contains("--play") { guess = 4; play() }
        }
        .task(id: ticker) {
            while playing, let run = replay, step < run.frames.count-1 {
                do { try await Task.sleep(for: .milliseconds(large ? 185 : 300)) } catch { return }
                if Task.isCancelled || !playing { return }
                step += 1
                if step == run.frames.count-1 { playing = false }
            }
        }
    }
}

#if !JOURNEY_TEST
@main
struct KarelApp: App {
    var body: some Scene {
        #if os(macOS)
        Window("Karel", id: "mission") {
            Group {
                if CommandLine.arguments.contains(where: { ["--refuta","--classic","--play","--step","--faro"].contains($0) }) {
                    Mission()
                } else {
                    Journey()
                }
            }.frame(minWidth: 940, minHeight: 680)
                .onAppear {
                    NSApp.activate(ignoringOtherApps: true)
                    #if DEBUG
                    if let path = ProcessInfo.processInfo.environment["KAREL_CAPTURE"] {
                        DispatchQueue.main.asyncAfter(deadline: .now() + (CommandLine.arguments.contains("--play") ? 16.5 : 1.5)) {
                            guard let view = NSApp.windows.first(where: { $0.title == "Karel" })?.contentView,
                                  let bitmap = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { return }
                            view.cacheDisplay(in: view.bounds, to: bitmap)
                            try? bitmap.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: path))
                        }
                    }
                    #endif
                }
        }.defaultSize(width: 1060, height: 738)
        #elseif os(iOS)
        WindowGroup {
            if CommandLine.arguments.contains(where: { ["--refuta","--classic","--play","--step","--faro"].contains($0) }) {
                Mission()
            } else {
                FirstChallenge()
            }
        }
        #else
        WindowGroup { Mission() }
        #endif
    }
}
#endif
