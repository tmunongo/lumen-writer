import SwiftUI

struct WritingGoal: Codable, Equatable {
    let words: Int
    // Store a civil date so the deadline travels with the project across time zones.
    let deadline: DateComponents?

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
    func setWritingGoal(_ goal: WritingGoal?, replacing original: WritingGoal?, project: UUID) throws {
        if let goal, goal.words <= 0 { throw CheckInput("Enter a word target greater than zero.") }
        try changeBook { book, _ in
            guard book.id == project, book.writingGoal == original else {
                throw CheckInput("The writing goal changed. Reopen it to see the latest target.")
            }
            book.writingGoal = goal
        }
    }
}

struct WritingGoalButton: View {
    @ObservedObject var model: Workspace
    let book: Manuscript
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.colorScheme) private var appearance
    @State private var editing = false
    @State private var original: WritingGoal?

    var body: some View {
        let count = model.manuscriptWordCount
        let goal = book.writingGoal
        let reached = goal.map { (count ?? 0) >= $0.words } ?? false
        Button {
            original = goal
            editing = true
        } label: {
            HStack(spacing: 10) {
                if let goal {
                    dial(count: count, goal: goal, reached: reached)
                }
                VStack(alignment: .leading, spacing: 2) {
                    if let goal {
                        Text("Goal · \(Self.wordLabel(goal.words))")
                            .font(.caption.weight(.medium)).foregroundStyle(captionColor)
                    }
                    HStack(alignment: .firstTextBaseline, spacing: 4) {
                        Text(count?.formatted() ?? "—")
                            .font(.system(size: 21, weight: .semibold)).monospacedDigit()
                        Text(count == 1 ? "word" : "words").font(.callout).foregroundStyle(captionColor)
                    }.lineLimit(1).minimumScaleFactor(0.7)
                    if let goal {
                        if reached {
                            Text("Goal reached").font(.caption.weight(.medium))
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
            }
            .padding(.vertical, 4).frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(book.writingGoal == nil ? "Set writing goal" : "Edit writing goal")
        .accessibilityValue(accessibleProgress(count: count))
        .help(goal.map { "Edit writing goal of \(Self.wordLabel($0.words))" } ?? "Set a writing goal")
        .popover(isPresented: $editing, arrowEdge: .trailing) {
            WritingGoalForm(original: original) { goal in
                try model.setWritingGoal(goal, replacing: original, project: book.id)
                editing = false
            }
        }
    }

    private var captionColor: Color {
        appearance == .light ? .primary.opacity(0.72) : Color(nsColor: .secondaryLabelColor)
    }

    private static func wordLabel(_ count: Int) -> String {
        count == 1 ? "1 word" : "\(count.formatted()) words"
    }

    private func dial(count: Int?, goal: WritingGoal, reached: Bool) -> some View {
        let fraction = count.map { min(1, Double($0) / Double(max(1, goal.words))) }
        return ZStack {
            Circle().fill(Color.accentColor.opacity(0.07))
            Circle().strokeBorder(Color.accentColor.opacity(0.22), lineWidth: 4)
            if let fraction, fraction > 0 {
                Circle().inset(by: 2).trim(from: 0, to: fraction)
                    .stroke(Color.accentColor, style: StrokeStyle(lineWidth: 4, lineCap: .round))
                    .rotationEffect(.degrees(-90))
            }
            if reached {
                Image(systemName: "checkmark").font(.system(size: 15, weight: .semibold))
            } else if let fraction {
                Text(fraction, format: .percent.precision(.fractionLength(0)).rounded(rule: .down))
                    .font(.system(size: 10, weight: .semibold)).monospacedDigit()
            } else {
                Text("—").foregroundStyle(.secondary)
            }
        }
        .frame(width: 42, height: 42).accessibilityHidden(true)
        .animation(reduceMotion ? nil : .easeOut(duration: 0.22), value: fraction)
    }

    private func accessibleProgress(count: Int?) -> String {
        let words = count.map(Self.wordLabel) ?? "Word count unavailable"
        guard let goal = book.writingGoal else { return words }
        let progress = words + " of " + goal.words.formatted()
        if let count, count >= goal.words { return progress + ", goal reached" }
        return goal.daysLeft(on: .now).map { progress + ", " + Self.countdown($0) } ?? progress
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

private struct WritingGoalForm: View {
    let original: WritingGoal?
    let save: (WritingGoal?) throws -> Void
    @Environment(\.dismiss) private var dismiss
    @FocusState private var enteringTarget: Bool
    @State private var input: String
    @State private var dated: Bool
    @State private var date: Date
    @State private var error: String?

    init(original: WritingGoal?, save: @escaping (WritingGoal?) throws -> Void) {
        self.original = original
        self.save = save
        _input = State(initialValue: original?.words.formatted() ?? "")
        _dated = State(initialValue: original?.deadline != nil)
        _date = State(initialValue: original?.deadline.flatMap { WritingGoal.calendar.date(from: $0) } ?? .now)
    }

    var body: some View {
        let target = WritingGoal.target(from: input)
        VStack(alignment: .leading, spacing: 12) {
            Text("Writing Goal").font(.headline)
            LabeledContent("Target words") {
                TextField("e.g. \(60000.formatted())", text: $input)
                    .accessibilityLabel("Target words").focused($enteringTarget)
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
                    submit(WritingGoal(words: target, deadline: deadline))
                }.keyboardShortcut(.defaultAction).disabled(target == nil)
            }
        }
        .padding(16).frame(width: 300).onAppear { enteringTarget = true }
    }

    private func submit(_ goal: WritingGoal?) {
        do { try save(goal) } catch { self.error = error.localizedDescription }
    }
}
