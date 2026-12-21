#if os(iOS)
import SwiftUI
import UIKit

enum ChallengePalette {
    static let paper = Color(0xF6F5FB)
    static let surface = Color.white
    static let ink = Color(0x211C39)
    static let muted = Color(0x605D78)
    static let border = Color(0xE2DFEE)
    static let quiet = Color(0xEFEDF8)
    static let group = Color(0xF8F7FC)
    static let selection = Color(0xEDE9FE)
    static let play = Color.brand
    static let call = Color(0x2E3B8E)
    static let running = Color(0xE7F7EF)
    static let runningInk = Color(0x0F7B55)
    static let syntax = Color.brand
    static let number = Color(0x9E6307)
    static let wall = Color(0x211C39)
    static let grid = Color(0xEAE8F4)
    static let gridMajor = Color(0xCFCBE3)
}

struct ChallengeKeyStyle: ButtonStyle {
    var filled = false
    var tint: Color? = nil

    func makeBody(configuration: Configuration) -> some View {
        let bg = filled ? (tint ?? ChallengePalette.play) : (tint ?? ChallengePalette.quiet)
        configuration.label
            .foregroundStyle(filled ? .white : ChallengePalette.ink)
            .background(bg, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
            .contentShape(Rectangle())
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            .opacity(configuration.isPressed ? 0.82 : 1)
            .animation(.easeOut(duration: 0.1), value: configuration.isPressed)
    }
}

struct ChallengeSourceEditor: UIViewRepresentable {
    @Binding var text: String
    let activeLine: UInt32?
    let pause: () -> Void

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeUIView(context: Context) -> UITextView {
        let view = UITextView()
        view.delegate = context.coordinator
        view.font = UIFontMetrics(forTextStyle: .footnote)
            .scaledFont(for: .monospacedSystemFont(ofSize: 14, weight: .regular))
        view.adjustsFontForContentSizeCategory = true
        view.textColor = UIColor(ChallengePalette.ink)
        view.tintColor = UIColor(Color.brand)
        view.backgroundColor = .clear
        view.textContainerInset = UIEdgeInsets(top: 10, left: 6, bottom: 14, right: 6)
        view.autocorrectionType = .no
        view.autocapitalizationType = .none
        view.smartQuotesType = .no
        view.smartDashesType = .no
        view.accessibilityLabel = "Código fuente"
        view.accessibilityIdentifier = "challenge-source"
        return view
    }

    func updateUIView(_ view: UITextView, context: Context) {
        let coordinator = context.coordinator
        coordinator.editor = self
        let textChanged = view.text != text
        if textChanged { view.text = text }
        let contents = text as NSString
        let range = activeLine.flatMap { Self.lineRange(Int($0), in: contents) }
        guard textChanged || range != coordinator.highlight else { return }

        view.textStorage.removeAttribute(.backgroundColor, range: NSRange(location: 0, length: contents.length))
        if let range {
            view.textStorage.addAttribute(.backgroundColor, value: UIColor(ChallengePalette.running), range: range)
            if range != coordinator.highlight { view.scrollRangeToVisible(range) }
        } else if coordinator.highlight != nil && !view.isFirstResponder {
            view.scrollRangeToVisible(NSRange(location: 0, length: 0))
        }
        view.typingAttributes.removeValue(forKey: .backgroundColor)
        coordinator.highlight = range
    }

    private static func lineRange(_ line: Int, in text: NSString) -> NSRange? {
        guard line > 0 else { return nil }
        var start = 0
        for number in 1...line {
            guard start < text.length else { return nil }
            let range = text.lineRange(for: NSRange(location: start, length: 0))
            if number == line { return range }
            start = NSMaxRange(range)
        }
        return nil
    }

    final class Coordinator: NSObject, UITextViewDelegate {
        var editor: ChallengeSourceEditor
        var highlight: NSRange?

        init(_ editor: ChallengeSourceEditor) { self.editor = editor }

        func textViewDidBeginEditing(_ textView: UITextView) { editor.pause() }
        func textViewDidChange(_ textView: UITextView) { editor.text = textView.text }
    }
}

struct ChallengeExpressionField: View {
    @Binding var value: ChallengeExpression
    let type: ChallengeValue
    let routine: ChallengeRoutine?
    let functions: [ChallengeRoutine]

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if case .number(let number) = value {
                HStack(spacing: 8) {
                    HStack(spacing: 0) {
                        Button {
                            value = .number(max(0, number - 1))
                        } label: {
                            Image(systemName: "minus")
                                .font(.footnote.weight(.semibold))
                                .frame(width: 40, height: 40)
                        }
                        .buttonStyle(.borderless)
                        .accessibilityLabel("Reducir número")
                        TextField("Número", value: numberBinding, format: .number.grouping(.never))
                            .keyboardType(.numberPad)
                            .multilineTextAlignment(.center)
                            .monospacedDigit()
                            .font(.subheadline.weight(.semibold))
                            .frame(minWidth: 42, maxWidth: 68)
                        Button {
                            value = .number(min(999_999_999, number + 1))
                        } label: {
                            Image(systemName: "plus")
                                .font(.footnote.weight(.semibold))
                                .frame(width: 40, height: 40)
                        }
                        .buttonStyle(.borderless)
                        .accessibilityLabel("Aumentar número")
                    }
                    .background(ChallengePalette.quiet, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                    Spacer(minLength: 4)
                    menu
                }
            } else {
                menu
            }
            if case .apply(let name, let arguments) = value {
                let types = argumentTypes(name, count: arguments.count)
                ForEach(arguments.indices, id: \.self) { index in
                    ChallengeExpressionField(
                        value: Binding(
                            get: {
                                if case .apply(_, let current) = value, current.indices.contains(index) {
                                    return current[index]
                                }
                                return types[index].initial
                            },
                            set: { replacement in
                                guard case .apply(let operation, var current) = value,
                                      current.indices.contains(index) else { return }
                                current[index] = replacement
                                value = .apply(operation, current)
                            }
                        ),
                        type: types[index], routine: routine, functions: functions
                    )
                    .padding(.leading, 14)
                    .overlay(alignment: .leading) {
                        Rectangle().fill(Color.brand.opacity(0.25)).frame(width: 1)
                    }
                }
            }
        }
    }

    private var numberBinding: Binding<Int> {
        Binding {
            if case .number(let number) = value { return number }
            return 0
        } set: { value = .number(min(999_999_999, max(0, $0))) }
    }

    private var menu: some View {
        Menu {
            if type == .number {
                Button("Número") { value = .number(1) }
                ForEach(routine?.params ?? [], id: \.self) { name in
                    Button("Parámetro \(name)") { value = .name(name) }
                }
            }
            let operations = ChallengeOperator.all.filter { $0.output == type }
            Section(type == .condition ? "Sensores y constantes" : "Datos del tablero") {
                ForEach(operations.filter(\.inputs.isEmpty)) { operation in
                    Button(operation.title) { value = .name(operation.id) }
                }
            }
            Section("Operadores") {
                ForEach(operations.filter { !$0.inputs.isEmpty }) { operation in
                    Button(operation.title) { value = .apply(operation.id, operation.inputs.map(\.initial)) }
                }
                if type == .number {
                    Button("Sumar una cantidad") { value = .apply("succ", [.number(1), .number(1)]) }
                    Button("Restar una cantidad") { value = .apply("pred", [.number(1), .number(1)]) }
                }
            }
            let available = functions.filter { $0.result == type }
            if !available.isEmpty {
                Section("Funciones") {
                    ForEach(available) { function in
                        Button(function.signature) { value = function.call }
                    }
                }
            }
        } label: {
            Label(value.title, systemImage: "chevron.up.chevron.down")
                .font(.subheadline)
                .multilineTextAlignment(.leading)
                .frame(minHeight: 44, alignment: .leading)
                .contentShape(Rectangle())
        }
    }

    private func argumentTypes(_ name: String, count: Int) -> [ChallengeValue] {
        if let operation = ChallengeOperator.all.first(where: { $0.id == name }), operation.inputs.count == count {
            return operation.inputs
        }
        return Array(repeating: .number, count: count)
    }
}

struct ChallengeCommandForm: View {
    @Environment(\.dismiss) private var dismiss
    @State var command: ChallengeCommand
    let routine: ChallengeRoutine?
    let functions: [ChallengeRoutine]
    let save: (ChallengeCommand) -> Void

    var body: some View {
        NavigationStack {
            Form {
                if command.kind == .call {
                    if case .apply(let name, let args)? = command.expression {
                        Section(name) {
                            ForEach(args.indices, id: \.self) { index in
                                ChallengeExpressionField(
                                    value: Binding(
                                        get: {
                                            if case .apply(_, let current)? = command.expression { return current[index] }
                                            return args[index]
                                        },
                                        set: {
                                            if case .apply(_, var current)? = command.expression {
                                                current[index] = $0
                                                command.expression = .apply(name, current)
                                            }
                                        }
                                    ),
                                    type: .number, routine: routine, functions: functions
                                )
                            }
                        }
                    }
                } else {
                    let type: ChallengeValue = switch command.kind {
                    case .condition, .whileLoop: .condition
                    case .returnValue: routine?.result ?? .number
                    default: .number
                    }
                    Section(type.title) {
                        ChallengeExpressionField(
                            value: Binding(
                                get: { command.expression ?? type.initial },
                                set: { command.expression = $0 }
                            ),
                            type: type, routine: routine, functions: functions
                        )
                    }
                    if command.kind == .condition { Toggle("Agregar Sino", isOn: $command.otherwise) }
                }
            }
            .navigationTitle(command.title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancelar") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Guardar") { save(command); dismiss() }.fontWeight(.semibold)
                }
            }
        }
        .tint(.brand)
    }
}

struct ChallengeRoutineForm: View {
    @Environment(\.dismiss) private var dismiss
    @State var name: String
    @State private var parameters = 1
    @State private var result = ChallengeValue.void
    let names: [String]
    var embedded = false
    let save: (String, Int, ChallengeValue) -> Void

    var body: some View {
        if embedded {
            formContent
        } else {
            NavigationStack {
                formContent
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) { Button("Cancelar") { dismiss() } }
                    }
            }
            .tint(.brand)
        }
    }

    private var formContent: some View {
        Form {
            TextField("Nombre", text: $name)
                .textInputAutocapitalization(.never).autocorrectionDisabled()
            Stepper("Parámetros: \(parameters)", value: $parameters, in: 0...16)
            Picker("Devuelve", selection: $result) {
                ForEach(ChallengeValue.allCases, id: \.self) { Text($0 == .void ? "Sin valor" : $0.title).tag($0) }
            }
        }
        .navigationTitle("Nueva función")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .confirmationAction) {
                Button("Crear") {
                    save(name, parameters, result)
                    if !embedded { dismiss() }
                }
                .fontWeight(.semibold).disabled(!validName)
            }
        }
    }

    private var validName: Bool {
        name.range(of: #"^[a-zA-Z][a-zA-Z0-9_]*$"#, options: .regularExpression) != nil && !names.contains(name)
    }
}
#endif
