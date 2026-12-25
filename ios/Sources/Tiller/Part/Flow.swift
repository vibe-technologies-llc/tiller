import SwiftUI

struct Flow: Layout {
    var gap: CGFloat = 8

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout Void) -> CGSize {
        let rows = rows(of: subviews, in: proposal.width ?? .infinity)

        return CGSize(
            width: rows.map(\.width).max() ?? 0,
            height: rows.map(\.height).reduce(0, +) + gap * CGFloat(max(rows.count - 1, 0))
        )
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Void) {
        var down = bounds.minY

        for row in rows(of: subviews, in: bounds.width) {
            var across = bounds.minX

            for (index, size) in row.parts {
                subviews[index].place(at: CGPoint(x: across, y: down), proposal: ProposedViewSize(size))
                across += size.width + gap
            }

            down += row.height + gap
        }
    }

    private struct Row {
        var parts: [(index: Int, size: CGSize)] = []
        var width: CGFloat = 0
        var height: CGFloat = 0
    }

    private func rows(of subviews: Subviews, in width: CGFloat) -> [Row] {
        subviews.indices.reduce(into: []) { rows, index in
            let size = subviews[index].sizeThatFits(ProposedViewSize(width: width, height: nil))
            let beside = (rows.last?.width ?? 0) + gap + size.width

            if rows.isEmpty || beside > width {
                rows.append(Row(parts: [(index, size)], width: size.width, height: size.height))
            } else {
                rows[rows.count - 1].parts.append((index, size))
                rows[rows.count - 1].width = beside
                rows[rows.count - 1].height = max(rows[rows.count - 1].height, size.height)
            }
        }
    }
}
