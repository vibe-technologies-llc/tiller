package tiller.phone.page.mesh

data class MeshCell(val column: Int, val row: Int)

data class MeshRoom(
    val width: Float,
    val beside: Float,
    val under: Float,
    val columns: Int,
    val rows: Int,
    val tallest: Float,
) {
    val cellWidth = ((width - beside) / columns.coerceAtLeast(1)).coerceAtLeast(0f)
    val cellHeight = minOf(cellWidth, (tallest - under).coerceAtLeast(0f) / rows.coerceAtLeast(1))
    val height = cellHeight * rows.coerceAtLeast(1) + under

    fun left(across: Int) = beside + across * cellWidth

    fun cellUnder(x: Float, y: Float): MeshCell? {
        if (columns <= 0 || rows <= 0 || cellWidth <= 0f || cellHeight <= 0f) return null
        if (!x.isFinite() || !y.isFinite()) return null

        val across = x - beside
        if (across < 0f || y < 0f) return null

        val column = (across / cellWidth).toInt()
        val row = (y / cellHeight).toInt()

        return if (column in 0 until columns && row in 0 until rows) MeshCell(column, row) else null
    }
}
