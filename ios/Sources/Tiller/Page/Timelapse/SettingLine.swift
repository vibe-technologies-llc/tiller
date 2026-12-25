import SwiftUI
import TillerMobile
import TillerPhone

struct SettingLine: View {
    private static let mostSegments = 3

    let setting: ShownTimelapseSetting
    let presses: Presses

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            knob

            if let help = setting.help {
                Quiet(help)
            }

            if let refused = setting.refused {
                Quiet(refused)
            }
        }
    }

    @ViewBuilder
    private var knob: some View {
        switch setting.knob {
        case .switch(let isOn):
            Toggle(setting.label, isOn: Binding(get: { isOn }, set: turn))
                .frame(minHeight: 44)
                .opacity(setting.refused == nil ? 1 : 0.45)
                .accessibilityHint(setting.refused ?? "")

        case .number(let value, let scale):
            ValueSlider(
                name: setting.label,
                reported: value,
                reportedShown: (try? showNumber(scale: scale, value: value)) ?? "",
                scale: scale,
                refused: setting.refused
            ) { next, done in
                presses.press(.timelapse(deed: .setNumber(setting: setting.setting, value: next)), answered: done)
            }

        case .choice(let options, let chosen):
            if options.count <= Self.mostSegments {
                Choice(label: setting.label, names: options, chosen: chosen.map(Int.init) ?? -1, onChoose: choose)
            } else {
                Text(setting.label)

                Flow(gap: 8) {
                    ForEach(options.indices, id: \.self) { index in
                        PressButton(
                            label: options[index],
                            look: chosen.map(Int.init) == index ? .primary : .plain,
                            spoken: "\(setting.label): \(options[index])",
                            refused: setting.refused
                        ) {
                            choose(index)
                        }
                        .accessibilityAddTraits(chosen.map(Int.init) == index ? .isSelected : [])
                    }
                }
            }
        }
    }

    private func turn(_ isOn: Bool) {
        presses.press(.timelapse(deed: .turn(setting: setting.setting, isOn: isOn)))
    }

    private func choose(_ index: Int) {
        presses.press(.timelapse(deed: .choose(setting: setting.setting, option: UInt32(index))))
    }
}
