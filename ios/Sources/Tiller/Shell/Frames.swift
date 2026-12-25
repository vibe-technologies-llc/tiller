import SwiftUI

struct HeaderAbovePage: Layout {
    let isHeaderBeside: Bool

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout Void) -> CGSize {
        proposal.replacingUnspecifiedDimensions()
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Void) {
        guard subviews.count == 2 else { return }

        let room = ProposedViewSize(width: isHeaderBeside ? nil : bounds.width, height: nil)
        let header = subviews[0].sizeThatFits(room)
        let page =
            isHeaderBeside
            ? CGSize(width: max(bounds.width - header.width, 0), height: bounds.height)
            : CGSize(width: bounds.width, height: max(bounds.height - header.height, 0))

        subviews[0].place(
            at: CGPoint(x: bounds.maxX, y: bounds.minY), anchor: .topTrailing, proposal: ProposedViewSize(header))
        subviews[1].place(
            at: CGPoint(x: bounds.minX, y: bounds.maxY), anchor: .bottomLeading, proposal: ProposedViewSize(page))
    }
}

struct PageAndNavigation: Layout {
    let isNavigationBeside: Bool

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout Void) -> CGSize {
        proposal.replacingUnspecifiedDimensions()
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Void) {
        guard let page = subviews.first else { return }

        let navigation = subviews.dropFirst().first
        let room = ProposedViewSize(
            width: isNavigationBeside ? nil : bounds.width, height: isNavigationBeside ? bounds.height : nil)
        let taken = navigation?.sizeThatFits(room) ?? .zero

        navigation?.place(at: CGPoint(x: bounds.minX, y: bounds.maxY), anchor: .bottomLeading, proposal: room)
        page.place(
            at: CGPoint(x: bounds.maxX, y: bounds.minY),
            anchor: .topTrailing,
            proposal: ProposedViewSize(
                width: isNavigationBeside ? max(bounds.width - taken.width, 0) : bounds.width,
                height: isNavigationBeside ? bounds.height : max(bounds.height - taken.height, 0)
            )
        )
    }
}
