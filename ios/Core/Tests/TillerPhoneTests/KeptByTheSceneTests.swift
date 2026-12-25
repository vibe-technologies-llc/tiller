import Testing
import TillerMobile
import TillerPhone

@Suite struct KeptByTheSceneTests {
    @Test func `what was typed into a macro survives the app being ended`() {
        var typed = TypedFields()

        typed.fields = ["BED": "60", "NAME": #"a "quoted" one"#, "NOZZLE": "210", "SPEED": "80"]

        #expect(TypedFields(rawValue: typed.rawValue) == typed)
        #expect(TypedFields(rawValue: "damaged") == nil)
    }

    @Test func `every page here has the title every app gives it`() {
        let titles = PageHere.titles

        #expect(Set(titles.map(\.page)) == Set(PageHere.allCases))
        #expect(titles.allSatisfy { !$0.title.isEmpty })
    }
}
