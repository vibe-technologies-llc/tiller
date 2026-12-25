import SwiftUI
import TillerMobile
import TillerPhone

struct ProfilesPanel: View {
    let mesh: ShownMesh
    let line: Line

    @SceneStorage private var name: String

    init(mesh: ShownMesh, line: Line) {
        self.mesh = mesh
        self.line = line
        _name = SceneStorage(wrappedValue: "", "mesh.saveAs.\(line.saved.id)")
    }

    var body: some View {
        Panel(title: "Profiles") {
            ForEach(mesh.profiles, id: \.name) { profile in
                VStack(alignment: .leading, spacing: 6) {
                    HStack {
                        Text(profile.name)
                        Spacer(minLength: 12)

                        if let range = profile.range {
                            Text(range).font(.smallFigures)
                        }
                    }

                    if profile.isLoaded {
                        Quiet("Loaded")
                    }

                    Beside {
                        ActionButton(
                            button: profile.isLoaded ? mesh.clear : profile.load,
                            presses: line.presses,
                            spoken: "\((profile.isLoaded ? mesh.clear : profile.load).label) \(profile.name)",
                            fillsItsRoom: true
                        )
                        ActionButton(
                            button: profile.remove,
                            presses: line.presses,
                            look: .danger,
                            spoken: "\(profile.remove.label) \(profile.name)",
                            fillsItsRoom: true
                        )
                    }

                    if let refused = profile.remove.refused {
                        Quiet(refused)
                    }
                }
            }

            Field(label: "Save as", text: $name)
            PressButton(label: "Save", fillsItsRoom: true) {
                line.presses.press(.mesh(deed: .saveAs(profile: name)))
            }

            if let unsaved = mesh.unsaved {
                Quiet(unsaved)
                Deeds(buttons: [mesh.save], presses: line.presses)
            }
        }
    }
}
