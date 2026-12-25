package tiller.phone.film

sealed class FilmTrouble : Exception() {
    class NotReached : FilmTrouble()

    class NotGiven(val status: Int) : FilmTrouble()

    class TooLarge(val most: Long) : FilmTrouble()

    class NoRoom : FilmTrouble()

    class Unwanted : FilmTrouble()
}
