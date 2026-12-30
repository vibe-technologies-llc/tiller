import Testing

@testable import TillerPhone

struct PlaceHereTests {
    @Test func `a page of the bar selects its own tab`() {
        var place = PlaceHere()

        place.choose(.page(.console))

        #expect(place.tab == .page(.console))
        #expect(place.openPage == .console)
    }

    @Test func `more lists the other pages and stays selected in one of them`() {
        var place = PlaceHere()

        place.choose(.more)

        #expect(place.tab == .more)
        #expect(place.openPage == nil)

        place.open(.machine)

        #expect(place.tab == .more)
        #expect(place.openPage == .machine)
        #expect(place.titleOfTheWayBack == "More")

        place.goBack()

        #expect(place.openPage == nil)
    }

    @Test func `a page opened from another leads back to it`() {
        var place = PlaceHere()

        place.choose(.page(.files))
        place.open(.viewer)

        #expect(place.titleOfTheWayBack == PageHere.files.title)

        place.goBack()

        #expect(place.tab == .page(.files))
    }

    @Test func `pressing more inside one of its pages goes to the list`() {
        var place = PlaceHere()

        place.choose(.page(.files))
        place.open(.viewer)
        place.choose(.more)

        #expect(place.openPage == nil)

        place.open(.queue)
        place.goBack()

        #expect(place.openPage == nil)
    }

    @Test func `opening the page that is open keeps the way back`() {
        var place = PlaceHere()

        place.open(.viewer)
        place.open(.viewer)
        place.goBack()

        #expect(place.openPage == .dashboard)
    }

    @Test func `a place is read back as it was kept`() {
        var place = PlaceHere()

        place.choose(.page(.files))
        place.open(.viewer)

        #expect(PlaceHere(rawValue: place.rawValue) == place)

        place.choose(.more)

        #expect(PlaceHere(rawValue: place.rawValue) == place)
        #expect(PlaceHere(rawValue: "nonsense") == nil)
    }
}
