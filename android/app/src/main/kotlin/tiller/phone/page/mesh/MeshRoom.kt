package tiller.phone.page.mesh

class MeshRoom(width: Float, val beside: Float, val under: Float, columns: Int, rows: Int, tallest: Float) {
    val cellWidth = ((width - beside) / columns.coerceAtLeast(1)).coerceAtLeast(0f)
    val cellHeight = minOf(cellWidth, (tallest - under).coerceAtLeast(0f) / rows.coerceAtLeast(1))
    val height = cellHeight * rows.coerceAtLeast(1) + under

    fun left(across: Int) = beside + across * cellWidth
}
