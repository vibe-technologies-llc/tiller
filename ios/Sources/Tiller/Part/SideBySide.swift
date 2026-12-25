import SwiftUI

struct SideBySide: Layout {
    let inTheFirst: Int?
    let gap: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout Void) -> CGSize {
        let width = proposal.replacingUnspecifiedDimensions().width
        let heights = columns(of: subviews, in: width).map { $0.last.map { $0.down + $0.height } ?? 0 }

        return CGSize(width: width, height: heights.max() ?? 0)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Void) {
        let width = widthOfAColumn(subviews, in: bounds.width)

        for (column, parts) in columns(of: subviews, in: bounds.width).enumerated() {
            for part in parts {
                part.view.place(
                    at: CGPoint(x: bounds.minX + CGFloat(column) * (width + gap), y: bounds.minY + part.down),
                    proposal: ProposedViewSize(width: width, height: part.height)
                )
            }
        }
    }

    private struct Part {
        let view: LayoutSubview
        let down: CGFloat
        let height: CGFloat
    }

    private func split(_ subviews: Subviews) -> Int {
        inTheFirst.flatMap { (1..<max(subviews.count, 1)).contains($0) ? $0 : nil } ?? subviews.count
    }

    private func widthOfAColumn(_ subviews: Subviews, in width: CGFloat) -> CGFloat {
        split(subviews) < subviews.count ? max((width - gap) / 2, 0) : width
    }

    private func columns(of subviews: Subviews, in width: CGFloat) -> [[Part]] {
        let split = split(subviews)
        let each = widthOfAColumn(subviews, in: width)

        return [subviews.prefix(split), subviews.dropFirst(split)].map { column in
            var down: CGFloat = 0

            return column.map { view in
                let height = view.sizeThatFits(ProposedViewSize(width: each, height: nil)).height
                let part = Part(view: view, down: down, height: height)

                down += height > 0 ? height + gap : 0

                return part
            }
        }
    }
}
