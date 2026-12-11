import SwiftUI

enum GoalUnit: String, CaseIterable {
    case words, characters

    func label(for count: Int?) -> String {
        switch self {
        case .words: count == 1 ? "word" : "words"
        case .characters: count == 1 ? "character" : "characters"
        }
    }
}

struct SheetCounts {
    let words: Int
    let characters: Int

    init(_ text: String) {
        words = text.split(whereSeparator: \.isWhitespace).count
        // Character budgets measure the prose, including spaces, line breaks and composed characters.
        let prose = text.utf8.contains(where: { "#>*_".utf8.contains($0) }) ? PassageText(text).string : text
        let withoutCitations = prose.contains("[^") ? Source.markerPattern.stringByReplacingMatches(
            in: prose, range: NSRange(prose.startIndex..., in: prose), withTemplate: "") : prose
        characters = withoutCitations.count
    }

    subscript(unit: GoalUnit) -> Int { unit == .words ? words : characters }
}

enum GoalStatus {
    case below, met, over

    var color: Color {
        switch self { case .below: .blue; case .met: .green; case .over: .red }
    }
    var label: String {
        switch self { case .below: "Below target"; case .met: "On target"; case .over: "Over target" }
    }
    var indicatorSymbol: String {
        switch self { case .below: "circle"; case .met: "checkmark.circle.fill"; case .over: "exclamationmark.triangle.fill" }
    }
}

struct WritingGoal: Codable, Hashable {
    let amount: Int
    let unit: GoalUnit
    // Store a civil date so the deadline travels with the project across time zones.
    let deadline: DateComponents?

    init(amount: Int, unit: GoalUnit = .words, deadline: DateComponents? = nil) {
        self.amount = amount
        self.unit = unit
        self.deadline = deadline
    }

    // A word target retains the original manuscript format, including its optional deadline.
    private enum CodingKeys: String, CodingKey { case words, characters, deadline }
    init(from decoder: Decoder) throws {
        let fields = try decoder.container(keyedBy: CodingKeys.self)
        unit = fields.contains(.characters) ? .characters : .words
        amount = try fields.decode(Int.self, forKey: unit == .words ? .words : .characters)
        deadline = try fields.decodeIfPresent(DateComponents.self, forKey: .deadline)
    }
    func encode(to encoder: Encoder) throws {
        var fields = encoder.container(keyedBy: CodingKeys.self)
        try fields.encode(amount, forKey: unit == .words ? .words : .characters)
        try fields.encodeIfPresent(deadline, forKey: .deadline)
    }

    func status(at count: Int) -> GoalStatus {
        if count < amount { return .below }
        return count == amount ? .met : .over
    }

    static var calendar: Calendar {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .autoupdatingCurrent
        return calendar
    }

    static func target(from input: String, locale: Locale = .current) -> Int? {
        let text = input.trimmingCharacters(in: .whitespacesAndNewlines)
        if let value = Int(text), value > 0 { return value }
        let format = IntegerFormatStyle<Int>(locale: locale)
        guard let value = try? Int(text, format: format, lenient: false),
              value > 0, value.formatted(format) == text else { return nil }
        return value
    }

    func daysLeft(on day: Date, calendar: Calendar = Self.calendar) -> Int? {
        guard let deadline, let due = calendar.date(from: deadline) else { return nil }
        return calendar.dateComponents([.day], from: calendar.startOfDay(for: day), to: calendar.startOfDay(for: due)).day
    }
}

extension Workspace {
    func setWritingGoal(_ goal: WritingGoal?, replacing original: WritingGoal?, project: UUID, sheet: UUID? = nil) throws {
        if let goal, goal.amount <= 0 { throw CheckInput("Enter a target greater than zero.") }
        if sheet == nil && goal?.unit == .characters { throw CheckInput("Choose a word target for the project.") }
        try changeBook { book, _ in
            guard book.id == project else { throw ManuscriptError.invalid }
            let changed = CheckInput("The writing goal changed. Reopen it to see the latest target.")
            if let sheet {
                try book.updateSheet(sheet) { item in
                    guard item.writingGoal == original else { throw changed }
                    item.writingGoal = goal
                }
            } else {
                guard book.writingGoal == original else { throw changed }
                book.writingGoal = goal
            }
        }
    }
}

struct WritingGoalButton: View {
    @ObservedObject var model: Workspace
    let book: Manuscript
    var sheet: Sheet? = nil
    @Environment(\.colorScheme) private var appearance
    @State private var editing = false
    @State private var original: WritingGoal?

    private var goal: WritingGoal? {
        if let sheet { return sheet.writingGoal }
        return book.writingGoal
    }

    private var count: Int? {
        if let sheet { return model.count(for: sheet, unit: goal?.unit ?? .words) }
        return model.manuscriptWordCount
    }

    var body: some View {
        let scope = sheet == nil ? "Project" : model.kind.partLabel
        let unit = goal?.unit ?? .words
        let countText = count?.formatted() ?? "—"
        let progress = goal.map { "\(countText) of \($0.amount.formatted()) \(unit.label(for: $0.amount))" }
            ?? "\(countText) \(unit.label(for: count))"
        let status = count.flatMap { goal?.status(at: $0) }
        let description = [progress, status?.label, goal?.daysLeft(on: .now).map(Self.countdown)].compactMap { $0 }.joined(separator: ", ")
        Button {
            original = goal
            editing = true
        } label: {
            if sheet != nil {
                HStack(spacing: 6) {
                    if let goal {
                        GoalDial(count: count, goal: goal, compact: true)
                    } else {
                        Image(systemName: "target").accessibilityHidden(true)
                    }
                    Text("This \(scope.lowercased()) ·").foregroundStyle(captionColor)
                    Text(progress).monospacedDigit().foregroundStyle(.primary)
                }.font(.caption).padding(.vertical, 3).contentShape(Rectangle())
            } else {
                HStack(spacing: 10) {
                    if let goal { GoalDial(count: count, goal: goal) }
                    VStack(alignment: .leading, spacing: 2) {
                        if let goal {
                            Text("Goal · \(goal.amount.formatted()) \(unit.label(for: goal.amount))")
                                .font(.caption.weight(.medium)).foregroundStyle(captionColor)
                        }
                        HStack(alignment: .firstTextBaseline, spacing: 4) {
                            Text(countText).font(.system(size: 21, weight: .semibold)).monospacedDigit()
                            Text(unit.label(for: count)).font(.callout).foregroundStyle(captionColor)
                        }.lineLimit(1).minimumScaleFactor(0.7)
                        if let goal {
                            if let status, status != .below {
                                Text(status.label).font(.caption.weight(.medium))
                            } else if goal.deadline != nil {
                                TimelineView(.everyMinute) { context in
                                    if let days = goal.daysLeft(on: context.date) { Text(Self.countdown(days)) }
                                }.font(.caption).foregroundStyle(captionColor)
                            }
                        } else {
                            Label("Set a goal…", systemImage: "plus.circle")
                                .font(.caption.weight(.medium)).foregroundStyle(.tint)
                        }
                    }
                }.padding(.vertical, 4).frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
            }
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(goal == nil ? "Set" : "Edit") \(scope.lowercased()) goal")
        .accessibilityValue(count == nil ? "Count unavailable" : description)
        .help(goal == nil ? "Set a \(scope.lowercased()) goal" : description + ". Click to edit.")
        .popover(isPresented: $editing, arrowEdge: sheet == nil ? .trailing : .top) {
            WritingGoalForm(scope: scope, allowsCharacters: sheet != nil, original: original) { updated in
                try model.setWritingGoal(updated, replacing: original, project: book.id, sheet: sheet?.id)
                editing = false
            }
        }
    }

    private var captionColor: Color {
        appearance == .light ? .primary.opacity(0.72) : Color(nsColor: .secondaryLabelColor)
    }

    private static func countdown(_ days: Int) -> String {
        switch days {
        case 0: "Due today"
        case 1: "1 day left"
        case -1: "1 day overdue"
        case ..<0: "\((-days).formatted()) days overdue"
        default: "\(days.formatted()) days left"
        }
    }
}

struct SheetGoalDot: View {
    let goal: WritingGoal
    let count: Int?
    @Environment(\.accessibilityDifferentiateWithoutColor) private var useShapes

    private var description: String {
        guard let count else { return "Goal count unavailable" }
        return "\(goal.status(at: count).label) · \(count.formatted()) of \(goal.amount.formatted()) \(goal.unit.label(for: goal.amount))"
    }

    var body: some View {
        let status = count.map(goal.status)
        Group {
            if let status {
                if useShapes {
                    Image(systemName: status.indicatorSymbol)
                        .font(.system(size: 11, weight: .bold))
                } else {
                    Circle().fill().overlay { Circle().strokeBorder(.primary.opacity(0.28), lineWidth: 0.75) }
                        .frame(width: 8, height: 8)
                }
            } else {
                Image(systemName: "circle.dashed").font(.system(size: 9))
            }
        }
        .foregroundStyle(status?.color ?? .secondary).frame(width: 14, height: 16)
        .help(description).accessibilityElement(children: .ignore).accessibilityLabel("Goal, \(description)")
    }
}

private struct GoalDial: View {
    let count: Int?
    let goal: WritingGoal
    var compact = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let status = count.map(goal.status)
        let color = status?.color ?? .secondary
        let fraction = count.map { min(1, Double($0) / Double(max(1, goal.amount))) }
        let stroke: CGFloat = compact ? 2 : 4
        ZStack {
            Circle().fill(color.opacity(0.07))
            Circle().strokeBorder(color.opacity(0.25), lineWidth: stroke)
            if let fraction, fraction > 0 {
                Circle().inset(by: stroke / 2).trim(from: 0, to: fraction)
                    .stroke(color, style: StrokeStyle(lineWidth: stroke, lineCap: .round))
                    .rotationEffect(.degrees(-90))
            }
            if status == .met || status == .over {
                Image(systemName: status == .met ? "checkmark" : "exclamationmark")
                    .font(.system(size: compact ? 9 : 15, weight: .bold)).foregroundStyle(.primary)
            } else if !compact, let fraction {
                Text(fraction, format: .percent.precision(.fractionLength(0)).rounded(rule: .down))
                    .font(.system(size: 10, weight: .semibold)).monospacedDigit()
            }
        }.frame(width: compact ? 18 : 42, height: compact ? 18 : 42).accessibilityHidden(true)
            .animation(reduceMotion ? nil : .easeOut(duration: 0.22), value: fraction)
    }
}

private struct WritingGoalForm: View {
    let scope: String
    let allowsCharacters: Bool
    let original: WritingGoal?
    let save: (WritingGoal?) throws -> Void
    @Environment(\.dismiss) private var dismiss
    @FocusState private var enteringTarget: Bool
    @State private var unit: GoalUnit
    @State private var input: String
    @State private var dated: Bool
    @State private var date: Date
    @State private var error: String?

    init(scope: String, allowsCharacters: Bool, original: WritingGoal?, save: @escaping (WritingGoal?) throws -> Void) {
        self.scope = scope
        self.allowsCharacters = allowsCharacters
        self.original = original
        self.save = save
        _unit = State(initialValue: original?.unit ?? .words)
        _input = State(initialValue: original?.amount.formatted() ?? "")
        _dated = State(initialValue: original?.deadline != nil)
        _date = State(initialValue: original?.deadline.flatMap { WritingGoal.calendar.date(from: $0) } ?? .now)
    }

    var body: some View {
        let target = WritingGoal.target(from: input)
        VStack(alignment: .leading, spacing: 12) {
            Text("\(scope) Goal").font(.headline)
            if allowsCharacters {
                Picker("Measure", selection: $unit) {
                    ForEach(GoalUnit.allCases, id: \.self) { Text($0.rawValue.capitalized).tag($0) }
                }.pickerStyle(.segmented).labelsHidden().accessibilityLabel("Goal unit")
            }
            LabeledContent("Target \(unit.rawValue)") {
                TextField("e.g. \((allowsCharacters ? 500 : 60000).formatted())", text: $input)
                    .accessibilityLabel("Target \(unit.rawValue)").focused($enteringTarget)
            }
            Toggle("Set a deadline", isOn: $dated)
            if dated { DatePicker("Due date", selection: $date, displayedComponents: .date) }
            if let error { Text(error).font(.callout).foregroundStyle(.secondary) }
            HStack {
                if original != nil { Button("Remove Goal") { submit(nil) } }
                Spacer()
                Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
                Button("Save") {
                    guard let target else { return }
                    let deadline = dated ? WritingGoal.calendar.dateComponents([.year, .month, .day], from: date) : nil
                    submit(WritingGoal(amount: target, unit: unit, deadline: deadline))
                }.keyboardShortcut(.defaultAction).disabled(target == nil)
            }
        }
        .padding(16).frame(width: 300).onAppear { enteringTarget = true }
    }

    private func submit(_ goal: WritingGoal?) {
        do { try save(goal) } catch { self.error = error.localizedDescription }
    }
}
